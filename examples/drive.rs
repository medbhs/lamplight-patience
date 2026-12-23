//! Drives the real window with pointer and key events and saves pictures of it.
//! `cargo run --example drive -- OUTPUT_FOLDER klondike|spider` (needs a display; Xvfb is enough)

use lamplight_patience::app::App;
use lamplight_patience::game::{Grab, Hint, Kind, PileId};
use lamplight_patience::sound::Player;
use lamplight_patience::store::Store;
use lamplight_patience::ui::{Action, Dialog, Screen};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use std::path::PathBuf;
use std::time::{Duration, Instant};

type Pause = std::pin::Pin<Box<dyn Future<Output = ()>>>;

struct Driver {
    app: App,
    out: PathBuf,
}

/// Wait without blocking the event loop.
fn pause(ms: u64) -> Pause {
    let (done, wait) =
        (std::rc::Rc::new(std::cell::Cell::new(false)), std::rc::Rc::new(std::cell::RefCell::new(None::<std::task::Waker>)));
    let (d, w) = (done.clone(), wait.clone());
    slint::Timer::single_shot(Duration::from_millis(ms), move || {
        d.set(true);
        if let Some(waker) = w.borrow_mut().take() {
            waker.wake();
        }
    });
    Box::pin(std::future::poll_fn(move |cx| {
        if done.get() {
            return std::task::Poll::Ready(());
        }
        *wait.borrow_mut() = Some(cx.waker().clone());
        std::task::Poll::Pending
    }))
}

impl Driver {
    fn shot(&self, name: &str) {
        let picture = self.app.ui.window().take_snapshot().expect("snapshot");
        let file = std::fs::File::create(self.out.join(format!("{name}.png"))).unwrap();
        let mut encoder = png::Encoder::new(file, picture.width(), picture.height());
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_compression(png::Compression::High);
        encoder.write_header().unwrap().write_image_data(picture.as_bytes()).unwrap();
    }

    fn at(&self, x: f32, y: f32) -> LogicalPosition {
        LogicalPosition::new(x, y + self.app.ui.get_table_top())
    }

    fn press(&self, x: f32, y: f32) {
        let (position, button) = (self.at(x, y), PointerEventButton::Left);
        self.app.ui.window().dispatch_event(WindowEvent::PointerMoved { position });
        self.app.ui.window().dispatch_event(WindowEvent::PointerPressed { position, button });
    }

    fn slide(&self, x: f32, y: f32) {
        self.app.ui.window().dispatch_event(WindowEvent::PointerMoved { position: self.at(x, y) });
    }

    fn release(&self, x: f32, y: f32) {
        let (position, button) = (self.at(x, y), PointerEventButton::Left);
        self.app.ui.window().dispatch_event(WindowEvent::PointerReleased { position, button });
    }

    fn key(&self, text: &str) {
        self.app.ui.window().dispatch_event(WindowEvent::KeyPressed { text: text.into() });
        self.app.ui.window().dispatch_event(WindowEvent::KeyReleased { text: text.into() });
    }

    /// Ctrl and a letter, with the letter held long enough to repeat.
    fn ctrl(&self, letter: &str) {
        let control = slint::platform::Key::Control;
        self.app.ui.window().dispatch_event(WindowEvent::KeyPressed { text: control.into() });
        self.app.ui.window().dispatch_event(WindowEvent::KeyPressed { text: letter.into() });
        self.app.ui.window().dispatch_event(WindowEvent::KeyPressRepeated { text: letter.into() });
        self.app.ui.window().dispatch_event(WindowEvent::KeyReleased { text: letter.into() });
        self.app.ui.window().dispatch_event(WindowEvent::KeyReleased { text: control.into() });
    }

    fn table(&self) -> Vec<Vec<lamplight_patience::game::Seen>> {
        let c = self.app.controller.borrow();
        let game = c.game().unwrap();
        game.piles().into_iter().map(|p| game.cards(p)).collect()
    }

    /// Ctrl+A in a freshly dealt game that has at least one automatic move.
    async fn check_auto_move(&self, picture: &str) {
        let ui = &self.app.ui;
        self.settle().await;
        let opening = self.table();
        self.key("a");
        assert_eq!(self.moves(), 0, "A alone does nothing");
        ui.invoke_act(Action::Help);
        self.ctrl("a");
        assert_eq!(self.moves(), 0, "ignored while a dialog is open");
        ui.invoke_act(Action::Dismiss);
        ui.invoke_act(Action::Home);
        self.ctrl("a");
        assert_eq!(self.moves(), 0, "ignored outside the game");
        ui.invoke_act(if self.app.controller.borrow().game().unwrap().kind() == Kind::Spider {
            Action::Spider
        } else {
            Action::Klondike
        });

        let (grab, to) = { self.app.controller.borrow().game().unwrap().auto_move().unwrap() };
        let (point, _) = self.points(grab, to);
        self.press(point.0, point.1);
        self.ctrl("a");
        assert_eq!(self.moves(), 0, "ignored while cards are held");
        self.release(point.0, point.1);
        self.settle().await;

        self.ctrl("a");
        assert_eq!(self.moves(), 1, "exactly one move");
        assert!(self.app.controller.borrow().busy(), "the move is animated");
        let moved = self.table();
        assert_ne!(moved, opening);
        self.settle().await;
        self.key("z");
        self.settle().await;
        assert_eq!(self.table(), opening, "undo takes it back");
        self.ctrl("y");
        self.settle().await;
        assert_eq!(self.table(), moved, "Ctrl+Y redoes it");
        // The held key repeated, but there was only one move to redo.
        assert_eq!((self.moves(), ui.get_message().as_str()), (3, "Nothing to redo."));

        let mut presses = 0;
        while self.app.controller.borrow().game().unwrap().auto_move().is_some() {
            let before = self.moves();
            self.ctrl("a");
            assert_eq!(self.moves(), before + 1);
            presses += 1;
            assert!(presses < 300);
        }
        self.settle().await;
        let before = self.moves();
        self.ctrl("a");
        assert_eq!((self.moves(), ui.get_message().as_str()), (before, "No automatic move available."));
        pause(50).await;
        self.shot(picture);
        println!("{picture}: {presses} automatic moves in a row");
        self.key("r");
        self.settle().await;
    }

    fn moves(&self) -> u32 {
        self.app.controller.borrow().game().unwrap().moves()
    }

    /// A point on the visible strip of a card, and the middle of where it should land.
    fn points(&self, grab: Grab, to: PileId) -> ((f32, f32), (f32, f32)) {
        let c = self.app.controller.borrow();
        let layout = c.layout().unwrap();
        let card = layout.cards.iter().find(|p| p.at == grab).unwrap();
        let land = layout.landing(to).unwrap();
        ((card.x + 20.0, card.y + 6.0), (land.x + 20.0, land.y + 6.0))
    }

    async fn settle(&self) {
        let limit = Instant::now() + Duration::from_secs(20);
        while self.app.controller.borrow().busy() && Instant::now() < limit {
            pause(20).await;
        }
        assert!(!self.app.controller.borrow().busy(), "animation never ended");
        pause(30).await;
    }

    /// Follow hints using only the mouse until the game is won or stuck.
    async fn play_by_mouse(&self, picture: Option<&str>) -> bool {
        for step in 0..500 {
            while self.app.controller.borrow().busy() && !self.app.controller.borrow().game().unwrap().won() {
                pause(20).await;
            }
            if self.app.controller.borrow().game().unwrap().won() {
                return true;
            }
            let before = self.moves();
            let hint = self.app.controller.borrow().game().unwrap().hint();
            match hint {
                Hint::Move(grab, to) => {
                    let (a, b) = self.points(grab, to);
                    self.press(a.0, a.1);
                    self.slide((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0 + 10.0);
                    self.slide(b.0 + 8.0, b.1 + 8.0);
                    if let Some(name) = picture.filter(|_| step == 12) {
                        self.shot(name);
                    }
                    self.release(b.0 + 8.0, b.1 + 8.0);
                }
                Hint::Deal => {
                    let r = { self.app.controller.borrow().layout().unwrap().landing(PileId::Stock).unwrap() };
                    self.press(r.x + 9.0, r.y + 9.0);
                    self.release(r.x + 9.0, r.y + 9.0);
                }
                Hint::Nothing => return false,
            }
            assert_eq!(self.moves(), before + 1, "the pointer did not perform {hint:?}");
        }
        false
    }

    fn start(&self, kind: Kind, number: u64) {
        self.app.controller.borrow_mut().start(kind, number);
    }

    async fn klondike(&self, klondike: u64) {
        let ui = &self.app.ui;
        pause(400).await;
        self.shot("01-home");

        self.start(Kind::Klondike, klondike);
        pause(700).await;
        self.shot("02-dealing");
        self.settle().await;
        pause(300).await;
        self.shot("03-klondike");
        self.check_auto_move("16-auto-klondike").await;

        // A drop on nothing puts the card back and is not a move.
        let r = { self.app.controller.borrow().layout().unwrap().landing(PileId::Column(6)).unwrap() };
        self.press(r.x + 20.0, r.y + 20.0);
        self.slide(r.x - 300.0, r.y + 300.0);
        self.release(r.x - 300.0, r.y + 300.0);
        self.settle().await;
        assert_eq!((self.moves(), self.app.controller.borrow().game().unwrap().can_undo()), (0, false));

        // A double-click sends this deal's ace home; so does a right-click.
        let (ace, _) = self.points(Grab { from: PileId::Column(6), index: 6 }, PileId::Home(0));
        for _ in 0..2 {
            self.press(ace.0, ace.1);
            self.release(ace.0, ace.1);
        }
        self.settle().await;
        let home = || self.app.controller.borrow().game().unwrap().cards(PileId::Home(0)).len();
        assert_eq!((self.moves(), home()), (1, 1), "double-click");
        self.key("r");
        self.settle().await;
        let (position, button) = (self.at(500.0, 500.0), PointerEventButton::Right);
        ui.window().dispatch_event(WindowEvent::PointerPressed { position, button });
        ui.window().dispatch_event(WindowEvent::PointerReleased { position, button });
        self.settle().await;
        assert!(home() >= 1, "right-click");
        self.key("r");
        self.settle().await;

        // Keys: deal, undo, hint.
        self.key("d");
        self.settle().await;
        self.key("z");
        self.settle().await;
        assert_eq!((self.moves(), ui.get_can_undo()), (2, false));
        self.key("h");
        pause(50).await;
        self.shot("04-hint");

        ui.invoke_act(Action::NewGame);
        assert_eq!(ui.get_dialog(), Dialog::Leave, "leaving a started game asks first");
        pause(50).await;
        self.shot("05-leave");
        ui.invoke_act(Action::Dismiss);
        ui.invoke_act(Action::Home);
        assert_eq!(ui.get_klondike_button(), "Continue");
        ui.invoke_act(Action::Klondike);
        assert_eq!((ui.get_screen(), self.moves()), (Screen::Table, 2), "the game is still there");

        self.key("r");
        self.settle().await;
        assert_eq!(self.moves(), 0);
        assert!(self.play_by_mouse(Some("06-drag")).await, "deal {klondike} should be won by hints");
        pause(1700).await;
        self.shot("07-floating");
        self.settle().await;
        pause(100).await;
        assert_eq!(ui.get_dialog(), Dialog::Won);
        self.shot("08-won");

        for (dialog, name) in [
            (Action::Options, "09-options"),
            (Action::Statistics, "10-statistics"),
            (Action::Help, "11-help"),
            (Action::About, "18-about"),
        ] {
            ui.invoke_act(dialog);
            pause(100).await;
            self.shot(name);
        }
    }

    async fn spider(&self, spider: u64) {
        let ui = &self.app.ui;
        pause(400).await;
        self.start(Kind::Spider, spider);
        self.settle().await;
        self.shot("12-spider");
        self.check_auto_move("17-auto-spider").await;
        assert!(self.play_by_mouse(Some("13-spider-drag")).await, "deal {spider} should be won by hints");
        self.settle().await;
        pause(100).await;
        assert_eq!(ui.get_dialog(), Dialog::Won);

        ui.set_suits(2);
        ui.set_card_back(2);
        ui.set_table_colour(1);
        ui.invoke_settings_changed();
        self.start(Kind::Spider, 6);
        for _ in 0..5 {
            self.settle().await;
            self.key("d");
        }
        self.settle().await;
        self.shot("14-spider-full");
        ui.window().set_size(slint::LogicalSize::new(860.0, 580.0));
        pause(500).await;
        self.shot("15-smallest");
    }
}

/// The first deal that following hints wins.
fn winnable(make: impl Fn(u64) -> Box<dyn lamplight_patience::game::Game>) -> u64 {
    (1..)
        .find(|&n| {
            let mut game = make(n);
            for _ in 0..500 {
                match game.hint() {
                    _ if game.won() => return true,
                    Hint::Move(grab, to) => drop(game.play(grab, to)),
                    Hint::Deal => drop(game.deal()),
                    Hint::Nothing => return false,
                }
            }
            false
        })
        .unwrap()
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("give an output folder"));
    std::fs::create_dir_all(&out).unwrap();
    // A folder of its own, so the player's settings and statistics are left alone.
    let data = out.join(format!("data-{}", std::process::id()));
    let store = Store::new(data.clone());
    let mut settings = store.load_settings();
    settings.sound = false;
    store.save_settings(&settings);
    let app = App::with(store, Player::new(data.join("sounds"))).unwrap();
    let spider = match std::env::args().nth(2).as_deref() {
        Some("klondike") => false,
        Some("spider") => true,
        _ => panic!("say klondike or spider"),
    };
    let number = if spider {
        winnable(|n| Box::new(lamplight_patience::spider::Spider::new(n, settings.suits)))
    } else {
        winnable(|n| Box::new(lamplight_patience::klondike::Klondike::new(n, settings.rules)))
    };

    app.ui.show().unwrap();
    let driver = Driver { app, out };
    slint::spawn_local(async move {
        if spider {
            driver.spider(number).await
        } else {
            driver.klondike(number).await
        }
        println!("all interface checks passed");
        slint::quit_event_loop().unwrap();
    })
    .unwrap();
    slint::run_event_loop().unwrap();
}
