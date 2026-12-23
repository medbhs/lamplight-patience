//! Connects a game to the window: input, animation, clock and dialogs.
//!
//! The game state is always ahead of the picture. A move changes the game at once, `sync`
//! works out where every card now belongs, and `tick` glides the sprites there.

use crate::art::{self, Sheet};
use crate::cards::{Card, Rank, Suit, random_deal};
use crate::game::{Game, Grab, Hint, Kind, Outcome, PileId};
use crate::klondike::{Draw, Klondike, Scoring};
use crate::layout::{Layout, Rect, arrange};
use crate::sound::{Player, Sound};
use crate::spider::{Spider, Suits};
use crate::store::{Settings, Store, folder};
use crate::ui::{Action, Dialog, Look, MainWindow, Screen, Spot, Sprite, StatRow};
use slint::{ComponentHandle, Global, Model, ModelRc, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

const DOUBLE_CLICK: Duration = Duration::from_millis(420);
const FLOAT_SECONDS: f32 = 3.2;

/// One card on screen, gliding from where it was to where it belongs.
struct Actor {
    card: Card,
    from: (f32, f32),
    to: (f32, f32),
    was_up: bool,
    face_up: bool,
    /// Seconds; negative while waiting to start.
    time: f32,
    length: f32,
}

impl Actor {
    fn progress(&self) -> f32 {
        if self.length <= 0.0 { 1.0 } else { (self.time / self.length).clamp(0.0, 1.0) }
    }

    fn moving(&self) -> bool {
        self.time < self.length
    }

    fn position(&self) -> (f32, f32) {
        let ease = 1.0 - (1.0 - self.progress()).powi(3);
        (self.from.0 + (self.to.0 - self.from.0) * ease, self.from.1 + (self.to.1 - self.from.1) * ease)
    }
}

struct Drag {
    grab: Grab,
    cards: Vec<Card>,
    start: (f32, f32),
    now: (f32, f32),
}

struct Click {
    card: Card,
    when: Instant,
}

pub struct Controller {
    me: Weak<RefCell<Controller>>,
    ui: slint::Weak<MainWindow>,
    store: Store,
    settings: Settings,
    player: Player,
    sheet: Sheet,
    sheet_width: f32,
    game: Option<Box<dyn Game>>,
    layout: Option<Layout>,
    actors: Vec<Actor>,
    sprites: Rc<VecModel<Sprite>>,
    drag: Option<Drag>,
    last_click: Option<Click>,
    finishing: bool,
    /// Seconds into the winning animation.
    floating: Option<f32>,
    /// This game is already in the statistics.
    recorded: bool,
    elapsed: Duration,
    next: Option<Kind>,
    last_frame: Instant,
    last_second: Instant,
    frames: Timer,
    clock: Timer,
    fade: Timer,
    sharpen: Timer,
}

pub struct App {
    pub ui: MainWindow,
    pub controller: Rc<RefCell<Controller>>,
}

impl App {
    pub fn new() -> Result<Self, slint::PlatformError> {
        let store = Store::new(folder("XDG_CONFIG_HOME", ".config"));
        let player = Player::new(folder("XDG_CACHE_HOME", ".cache"));
        Self::with(store, player)
    }

    pub fn with(store: Store, player: Player) -> Result<Self, slint::PlatformError> {
        let ui = MainWindow::new()?;
        // Slint reads this when the window is first shown.
        slint::set_xdg_app_id(app_id())?;
        ui.set_version(env!("CARGO_PKG_VERSION").into());
        let settings = store.load_settings();
        let sprites = Rc::new(VecModel::default());
        ui.set_sprites(ModelRc::from(sprites.clone()));
        ui.set_sound_available(player.available());

        let picture = |suit, number: usize| {
            let rank = Rank::all().nth(number - 1).expect("rank between 1 and 13");
            art::rasterise(&art::face_svg(Card { suit, rank, copy: 0 }), 300, 420)
        };
        ui.set_klondike_pictures(images(vec![picture(Suit::Spades, 13), picture(Suit::Hearts, 12), picture(Suit::Clubs, 11)]));
        ui.set_spider_pictures(images(vec![
            picture(Suit::Diamonds, 1),
            picture(Suit::Spades, 1),
            picture(Suit::Hearts, 1),
            picture(Suit::Clubs, 1),
        ]));
        ui.set_backs(images((0..3).map(|i| art::rasterise(&art::back_svg(i), 112, 157)).collect()));

        let controller = Rc::new_cyclic(|me| {
            RefCell::new(Controller {
                me: me.clone(),
                ui: ui.as_weak(),
                sheet: Sheet::new(100.0, settings.back),
                sheet_width: 100.0,
                store,
                settings,
                player,
                game: None,
                layout: None,
                actors: vec![],
                sprites,
                drag: None,
                last_click: None,
                finishing: false,
                floating: None,
                recorded: true,
                elapsed: Duration::ZERO,
                next: None,
                last_frame: Instant::now(),
                last_second: Instant::now(),
                frames: Timer::default(),
                clock: Timer::default(),
                fade: Timer::default(),
                sharpen: Timer::default(),
            })
        });
        controller.borrow().show_settings();

        fn on(c: &Rc<RefCell<Controller>>, f: impl Fn(&mut Controller) + 'static) -> impl Fn() + 'static {
            let c = c.clone();
            move || f(&mut c.borrow_mut())
        }
        fn at(c: &Rc<RefCell<Controller>>, f: impl Fn(&mut Controller, f32, f32) + 'static) -> impl Fn(f32, f32) + 'static {
            let c = c.clone();
            move |x, y| f(&mut c.borrow_mut(), x, y)
        }
        let c = controller.clone();
        ui.on_act(move |action| c.borrow_mut().act(action));
        ui.on_settings_changed(on(&controller, Controller::read_settings));
        ui.on_resized(on(&controller, Controller::resized));
        ui.on_send_home(on(&controller, Controller::send_home));
        ui.on_grab(at(&controller, Controller::grab));
        ui.on_drag(at(&controller, Controller::drag_to));
        ui.on_release(at(&controller, Controller::release));
        let tick = on(&controller, Controller::tick_clock);
        controller.borrow().clock.start(TimerMode::Repeated, Duration::from_millis(250), tick);
        Ok(App { ui, controller })
    }

    pub fn run(&self) -> Result<(), slint::PlatformError> {
        let result = self.ui.run();
        self.controller.borrow_mut().abandon();
        result
    }
}

/// Flatpak renames the launcher after its own ID, and says so in the environment.
fn app_id() -> String {
    std::env::var("FLATPAK_ID").unwrap_or_else(|_| crate::APP_ID.into())
}

fn images(list: Vec<slint::Image>) -> ModelRc<slint::Image> {
    ModelRc::new(VecModel::from(list))
}

fn spot(r: Rect, label: &str) -> Spot {
    Spot { x: r.x, y: r.y, w: r.w, h: r.h, label: label.into() }
}

fn clock_text(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl Controller {
    fn ui(&self) -> MainWindow {
        self.ui.upgrade().expect("the window outlives its callbacks")
    }

    pub fn game(&self) -> Option<&dyn Game> {
        self.game.as_deref()
    }

    pub fn layout(&self) -> Option<&Layout> {
        self.layout.as_ref()
    }

    pub fn busy(&self) -> bool {
        self.floating.is_some() || self.finishing || self.actors.iter().any(Actor::moving)
    }

    // ---- Starting and leaving games ----

    pub fn start(&mut self, kind: Kind, number: u64) {
        self.abandon();
        self.game = Some(match kind {
            Kind::Klondike => Box::new(Klondike::new(number, self.settings.rules)),
            Kind::Spider => Box::new(Spider::new(number, self.settings.suits)),
        });
        self.begin();
    }

    fn begin(&mut self) {
        self.recorded = false;
        self.elapsed = Duration::ZERO;
        self.finishing = false;
        self.floating = None;
        self.drag = None;
        self.actors.clear();
        self.sprites.set_vec(vec![]);
        let ui = self.ui();
        ui.set_screen(Screen::Table);
        ui.set_dialog(Dialog::None);
        ui.set_message("".into());
        self.clear_glows();
        self.sync();
        self.deal_in();
        self.sound(Sound::Deal);
        self.refresh();
    }

    /// Send every card out from the stock, one after another.
    fn deal_in(&mut self) {
        let Some(layout) = &self.layout else { return };
        let Some(origin) = layout.landing(PileId::Stock) else { return };
        if !self.settings.animation {
            return;
        }
        let places: HashMap<Card, Grab> = layout.cards.iter().map(|c| (c.card, c.at)).collect();
        for actor in &mut self.actors {
            if let Some(Grab { from: PileId::Column(i), index }) = places.get(&actor.card) {
                actor.from = (origin.x, origin.y);
                actor.was_up = false;
                actor.length = 0.28;
                actor.time = -(*index as f32 * 0.1 + *i as f32 * 0.022);
            }
        }
        self.animate();
    }

    fn unfinished(&self) -> bool {
        !self.recorded && self.game().is_some_and(|g| g.moves() > 0 && !g.won())
    }

    /// Count a started but unfinished game as lost.
    pub fn abandon(&mut self) {
        if self.unfinished()
            && let Some(game) = self.game()
        {
            self.store.finish(game.stats_key(), None);
        }
        self.recorded = true;
    }

    fn request(&mut self, kind: Kind) {
        if self.unfinished() {
            self.next = Some(kind);
            self.ui().set_dialog(Dialog::Leave);
        } else {
            self.start(kind, random_deal());
        }
    }

    fn open(&mut self, kind: Kind) {
        let resume = self.game().is_some_and(|g| g.kind() == kind && !g.won());
        if resume {
            self.ui().set_screen(Screen::Table);
            self.sync();
            self.refresh();
        } else {
            self.request(kind);
        }
    }

    pub fn act(&mut self, action: Action) {
        let ui = self.ui();
        match action {
            Action::Klondike => self.open(Kind::Klondike),
            Action::Spider => self.open(Kind::Spider),
            Action::NewGame => {
                if let Some(kind) = self.game().map(|g| g.kind()) {
                    self.request(kind);
                }
            }
            Action::Leave => {
                if let Some(kind) = self.next.take() {
                    self.start(kind, random_deal());
                }
            }
            Action::Restart => {
                if let Some(game) = &mut self.game {
                    game.restart();
                    self.begin();
                }
            }
            Action::Undo => self.undo(),
            Action::Redo => self.redo(),
            Action::Hint => self.hint(),
            Action::AutoMove => self.auto_move(),
            Action::Finish => {
                if self.game().is_some_and(|g| g.finishing_move().is_some()) {
                    self.finishing = true;
                    self.animate();
                }
            }
            Action::Deal => self.deal(),
            Action::Home => {
                self.release_drag();
                self.floating = None;
                ui.set_dialog(Dialog::None);
                ui.set_screen(Screen::Home);
                self.refresh();
            }
            Action::Options => ui.set_dialog(Dialog::Options),
            Action::Help => ui.set_dialog(Dialog::Help),
            Action::About => ui.set_dialog(Dialog::About),
            Action::Statistics => {
                self.show_statistics();
                ui.set_dialog(Dialog::Statistics);
            }
            Action::ClearStatistics => {
                if ui.get_dialog() == Dialog::Clear {
                    self.store.clear_statistics();
                    self.show_statistics();
                    ui.set_dialog(Dialog::Statistics);
                } else {
                    ui.set_dialog(Dialog::Clear);
                }
            }
            Action::Dismiss => ui.set_dialog(match ui.get_dialog() {
                Dialog::Clear => Dialog::Statistics,
                _ => Dialog::None,
            }),
            Action::ToggleSound => {
                self.settings.sound = !self.settings.sound;
                self.store.save_settings(&self.settings);
                self.show_settings();
                self.say(if self.settings.sound { "Sound on" } else { "Sound off" });
            }
        }
    }

    // ---- Playing ----

    fn blocked(&self) -> bool {
        self.finishing || self.floating.is_some() || self.game().is_none_or(|g| g.won()) || self.ui().get_dialog() != Dialog::None
    }

    fn undo(&mut self) {
        if self.blocked() {
            return;
        }
        self.release_drag();
        if self.game.as_mut().is_some_and(|g| g.undo()) {
            self.sound(Sound::Lift);
            self.after_change();
        }
    }

    fn redo(&mut self) {
        if self.blocked() || self.drag.is_some() {
            return;
        }
        if self.game.as_mut().is_some_and(|g| g.redo()) {
            self.sound(Sound::Place);
            self.after_change();
        } else {
            self.say("Nothing to redo.");
        }
    }

    fn deal(&mut self) {
        if self.blocked() {
            return;
        }
        self.release_drag();
        match self.game.as_mut().map(|g| g.deal()) {
            Some(Ok(outcome)) => {
                self.sound(if outcome.went_home { Sound::Home } else { Sound::Deal });
                self.after_change();
            }
            Some(Err(reason)) => {
                self.sound(Sound::Refuse);
                self.say(reason);
            }
            None => {}
        }
    }

    fn play(&mut self, grab: Grab, to: PileId) -> Option<Outcome> {
        let outcome = self.game.as_mut()?.play(grab, to)?;
        self.sound(if outcome.went_home { Sound::Home } else { Sound::Place });
        self.after_change();
        Some(outcome)
    }

    fn after_change(&mut self) {
        self.clear_glows();
        self.sync();
        self.refresh();
        if self.game().is_some_and(|g| g.won()) && !self.recorded {
            self.recorded = true;
            self.animate();
        }
    }

    fn hint(&mut self) {
        if self.blocked() {
            return;
        }
        let (Some(game), Some(layout)) = (self.game(), &self.layout) else { return };
        let glows: Vec<Spot> = match game.hint() {
            Hint::Move(grab, to) => [layout.span(grab), layout.landing(to)].into_iter().flatten().map(|r| spot(r, "")).collect(),
            Hint::Deal => layout.landing(PileId::Stock).map(|r| spot(r, "")).into_iter().collect(),
            Hint::Nothing => {
                self.sound(Sound::Refuse);
                self.ui().set_dialog(Dialog::Stuck);
                return;
            }
        };
        self.ui().set_glows(ModelRc::new(VecModel::from(glows)));
        self.sound(Sound::Hint);
        self.fade_later(1600);
    }

    /// Play one move for the player. Cards held by the pointer are left alone.
    fn auto_move(&mut self) {
        if self.blocked() || self.drag.is_some() {
            return;
        }
        self.last_click = None;
        match self.game().and_then(|g| g.auto_move()) {
            Some((grab, to)) => {
                self.ui().set_message("".into());
                self.play(grab, to);
            }
            None => self.say("No automatic move available."),
        }
    }

    fn send_home(&mut self) {
        if self.blocked() || self.drag.is_some() || self.game().is_none_or(|g| g.kind() != Kind::Klondike) {
            return;
        }
        let mut sent = false;
        while let Some(game) = &mut self.game {
            let next = game.piles().into_iter().filter(|p| matches!(p, PileId::Waste | PileId::Column(_))).find_map(|from| {
                let grab = Grab { from, index: game.cards(from).len().checked_sub(1)? };
                game.best_target(grab).filter(|to| matches!(to, PileId::Home(_))).map(|to| (grab, to))
            });
            let Some((grab, to)) = next else { break };
            game.play(grab, to);
            sent = true;
        }
        if sent {
            self.sound(Sound::Home);
            self.after_change();
        }
    }

    // ---- Pointer ----

    fn grab(&mut self, x: f32, y: f32) {
        if self.floating.is_some() {
            self.floating = Some(f32::MAX);
            return;
        }
        if self.blocked() {
            return;
        }
        self.release_drag();
        self.clear_glows();
        let (Some(game), Some(layout)) = (self.game(), &self.layout) else { return };
        let found = layout.card_at(x, y).map(|c| (c.card, c.at));
        if found.map(|f| f.1.from).or_else(|| layout.slot_at(x, y)) == Some(PileId::Stock) {
            self.last_click = None;
            return self.deal();
        }
        let Some((card, grab)) = found.filter(|f| game.can_pick(f.1)) else { return };
        let target = game.best_target(grab);
        let cards = layout.cards.iter().filter(|c| c.at.from == grab.from && c.at.index >= grab.index).map(|c| c.card).collect();
        let double = self.last_click.take().is_some_and(|c| c.card == card && c.when.elapsed() < DOUBLE_CLICK);
        if double {
            match target {
                Some(to) => drop(self.play(grab, to)),
                None => self.sound(Sound::Refuse),
            }
            return;
        }
        self.last_click = Some(Click { card, when: Instant::now() });
        self.drag = Some(Drag { grab, cards, start: (x, y), now: (x, y) });
        self.sound(Sound::Lift);
        self.paint();
    }

    fn drag_to(&mut self, x: f32, y: f32) {
        let Some(drag) = &mut self.drag else { return };
        drag.now = (x, y);
        if (x - drag.start.0).hypot(y - drag.start.1) > 4.0 {
            self.last_click = None;
        }
        let target = self.drop_target().and_then(|to| self.layout.as_ref()?.landing(to));
        let glows: Vec<Spot> = target.map(|r| spot(r, "")).into_iter().collect();
        self.ui().set_glows(ModelRc::new(VecModel::from(glows)));
        self.paint();
    }

    /// The legal pile that the dragged card covers most.
    fn drop_target(&self) -> Option<PileId> {
        let (drag, game, layout) = (self.drag.as_ref()?, self.game()?, self.layout.as_ref()?);
        let held = layout.cards.iter().find(|c| c.at == drag.grab)?;
        let rect = layout.rect(held);
        let rect = Rect { x: rect.x + drag.now.0 - drag.start.0, y: rect.y + drag.now.1 - drag.start.1, ..rect };
        game.piles()
            .into_iter()
            .filter(|&to| game.can_drop(drag.grab, to))
            .filter_map(|to| Some((to, layout.landing(to)?.overlap(&rect))))
            .filter(|&(_, area)| area > rect.w * rect.h * 0.04)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(to, _)| to)
    }

    fn release(&mut self, x: f32, y: f32) {
        let Some(drag) = &mut self.drag else { return };
        drag.now = (x, y);
        let travelled = (x - drag.start.0).hypot(y - drag.start.1) > 4.0;
        let (grab, target) = (drag.grab, self.drop_target());
        self.release_drag();
        self.clear_glows();
        match target {
            Some(to) if travelled => drop(self.play(grab, to)),
            _ => {
                if travelled {
                    self.sound(Sound::Refuse);
                }
                self.sync();
            }
        }
    }

    /// Let go of any held cards, leaving their sprites where the pointer put them.
    fn release_drag(&mut self) {
        let Some(drag) = self.drag.take() else { return };
        let (dx, dy) = (drag.now.0 - drag.start.0, drag.now.1 - drag.start.1);
        for actor in self.actors.iter_mut().filter(|a| drag.cards.contains(&a.card)) {
            let (x, y) = actor.position();
            // `sync` starts from here and glides to wherever the card belongs.
            actor.from = (x + dx, y + dy);
            actor.to = actor.from;
            actor.time = 0.0;
            actor.length = 0.0;
        }
    }

    // ---- Picture ----

    fn resized(&mut self) {
        if self.game.is_none() {
            return;
        }
        self.release_drag();
        self.clear_glows();
        self.sync();
        for actor in &mut self.actors {
            actor.time = actor.length;
        }
        self.paint();
    }

    /// Redraw the artwork once the window has stopped changing size.
    fn sharpen_later(&mut self) {
        let Some(layout) = &self.layout else { return };
        let width = layout.card_w * self.ui().window().scale_factor();
        if (width - self.sheet_width).abs() < 0.5 {
            return;
        }
        let me = self.me.clone();
        self.sharpen.start(TimerMode::SingleShot, Duration::from_millis(120), move || {
            if let Some(c) = me.upgrade() {
                let mut c = c.borrow_mut();
                c.sheet_width = width;
                c.sheet = Sheet::new(width, c.settings.back);
                c.paint();
            }
        });
    }

    /// Point every sprite at the place the game now gives its card.
    fn sync(&mut self) {
        let Some(game) = self.game.as_deref() else { return };
        let ui = self.ui();
        let layout = arrange(game, ui.get_table_width().max(300.0), ui.get_table_height().max(300.0));
        let mut old: HashMap<Card, Actor> = self.actors.drain(..).map(|a| (a.card, a)).collect();
        let animate = self.settings.animation;
        let mut wave = 0;
        for place in &layout.cards {
            let to = (place.x, place.y);
            let actor = match old.remove(&place.card) {
                Some(a) if a.to == to && a.face_up == place.face_up => a,
                Some(a) if animate => {
                    let from = a.position();
                    let distance = (to.0 - from.0).hypot(to.1 - from.1);
                    // Cards from the stock leave one behind another.
                    let delay = if !a.face_up && place.face_up && distance > 1.0 {
                        wave += 1;
                        (wave - 1) as f32 * 0.04
                    } else {
                        0.0
                    };
                    let length = 0.16 + (distance / 5000.0).min(0.16);
                    Actor { card: a.card, from, to, was_up: a.face_up, face_up: place.face_up, time: -delay, length }
                }
                _ => Actor {
                    card: place.card,
                    from: to,
                    to,
                    was_up: place.face_up,
                    face_up: place.face_up,
                    time: 0.0,
                    length: 0.0,
                },
            };
            self.actors.push(actor);
        }
        let vegas_done = |pile| pile == PileId::Stock && game.cards(PileId::Waste).is_empty();
        let slots: Vec<Spot> = layout
            .slots
            .iter()
            .map(|(pile, r)| {
                let label = match pile {
                    PileId::Home(_) if game.kind() == Kind::Klondike => "A",
                    PileId::Stock if game.kind() == Kind::Klondike && !vegas_done(*pile) => "↻",
                    _ => "",
                };
                spot(*r, label)
            })
            .collect();
        ui.set_slots(ModelRc::new(VecModel::from(slots)));
        self.layout = Some(layout);
        self.sharpen_later();
        self.animate();
        self.paint();
    }

    fn animate(&mut self) {
        if self.frames.running() {
            return;
        }
        self.last_frame = Instant::now();
        let me = self.me.clone();
        self.frames.start(TimerMode::Repeated, Duration::from_millis(16), move || {
            if let Some(c) = me.upgrade() {
                c.borrow_mut().tick();
            }
        });
    }

    fn tick(&mut self) {
        let step = self.last_frame.elapsed().as_secs_f32().min(0.05);
        self.last_frame = Instant::now();
        if let Some(time) = &mut self.floating {
            *time += step;
            if *time > FLOAT_SECONDS {
                self.floating = None;
                self.ui().set_dialog(Dialog::Won);
            }
            return self.paint();
        }
        for actor in &mut self.actors {
            actor.time = (actor.time + step).min(actor.length);
        }
        self.paint();
        if self.actors.iter().any(Actor::moving) {
            return;
        }
        if self.finishing {
            match self.game().and_then(|g| g.finishing_move()) {
                Some((grab, to)) => drop(self.play(grab, to)),
                None => self.finishing = false,
            }
            return;
        }
        self.frames.stop();
        let ui = self.ui();
        if self.game().is_some_and(|g| g.won()) && ui.get_dialog() == Dialog::None && ui.get_screen() == Screen::Table {
            self.celebrate();
        }
    }

    fn celebrate(&mut self) {
        let seconds = self.elapsed.as_secs();
        let Some(game) = self.game() else { return };
        let (key, score, moves) = (game.stats_key(), game.score(seconds), game.moves());
        let record = self.store.finish(key, Some((seconds, score)));
        let mut text = format!("{moves} moves in {}.", clock_text(seconds));
        if let Some(score) = score {
            text += &format!("\nScore: {score}");
        }
        text += &format!("\nWon {} of {} games.", record.won, record.played);
        let ui = self.ui();
        ui.set_dialog_text(text.into());
        self.sound(Sound::Win);
        if self.settings.animation {
            self.floating = Some(0.0);
            self.animate();
        } else {
            ui.set_dialog(Dialog::Won);
        }
    }

    fn paint(&self) {
        let Some(layout) = &self.layout else { return };
        let (w, h) = (layout.card_w, layout.card_h);
        let table = (self.ui().get_table_width(), self.ui().get_table_height());
        let held = |a: &Actor| self.drag.as_ref().is_some_and(|d| d.cards.contains(&a.card));
        let mut rows = Vec::with_capacity(self.actors.len());
        for (i, actor) in self.actors.iter().enumerate() {
            let (mut x, mut y) = actor.position();
            let mut face_up = actor.face_up;
            let (mut squeeze, mut opacity) = (1.0, 1.0);
            if actor.was_up != actor.face_up && actor.moving() {
                // Turn the card about its upright axis.
                let p = actor.progress();
                face_up = if p < 0.5 { actor.was_up } else { actor.face_up };
                squeeze = (1.0 - 2.0 * p).abs().max(0.03);
            }
            let lifted = held(actor);
            if lifted && let Some(drag) = &self.drag {
                x += drag.now.0 - drag.start.0;
                y += drag.now.1 - drag.start.1;
            }
            if let Some(time) = self.floating {
                // Cards drift upward like paper lanterns, spreading over the table.
                let turn = (i * 37 % self.actors.len()) as f32 / self.actors.len() as f32;
                let p = ((time - turn * 1.4) / 1.8).clamp(0.0, 1.0);
                let lane = (i * 61 % 97) as f32 / 97.0 * (table.0 - w);
                x += (lane - x) * (1.0 - (1.0 - p).powi(2)) + (p * 9.0 + i as f32).sin() * w * 0.18 * p;
                y -= p * p * (y + h * 1.2);
                opacity = 1.0 - p.powi(4);
            }
            let sprite = Sprite {
                picture: if face_up { self.sheet.face(actor.card) } else { self.sheet.back.clone() },
                x: x + w * (1.0 - squeeze) / 2.0,
                y,
                w: w * squeeze,
                h,
                opacity,
                lifted,
            };
            rows.push(((lifted, actor.moving()), sprite));
        }
        // Moving cards pass over resting ones; held cards are above everything.
        rows.sort_by_key(|r| r.0);
        if rows.len() != self.sprites.row_count() {
            return self.sprites.set_vec(rows.into_iter().map(|r| r.1).collect::<Vec<_>>());
        }
        for (i, (_, sprite)) in rows.into_iter().enumerate() {
            if self.sprites.row_data(i).as_ref() != Some(&sprite) {
                self.sprites.set_row_data(i, sprite);
            }
        }
    }

    // ---- Everything around the table ----

    fn sound(&self, sound: Sound) {
        if self.settings.sound {
            self.player.play(sound);
        }
    }

    fn clear_glows(&self) {
        self.ui().set_glows(ModelRc::default());
    }

    fn say(&mut self, text: &str) {
        self.ui().set_message(text.into());
        self.fade_later(2600);
    }

    fn fade_later(&mut self, milliseconds: u64) {
        let ui = self.ui.clone();
        self.fade.start(TimerMode::SingleShot, Duration::from_millis(milliseconds), move || {
            if let Some(ui) = ui.upgrade() {
                ui.set_glows(ModelRc::default());
                ui.set_message("".into());
            }
        });
    }

    fn tick_clock(&mut self) {
        let step = self.last_second.elapsed();
        self.last_second = Instant::now();
        let ui = self.ui();
        if self.unfinished() && !self.finishing && ui.get_dialog() == Dialog::None && ui.get_screen() == Screen::Table {
            self.elapsed += step;
            self.show_status();
        }
    }

    fn show_status(&self) {
        let Some(game) = self.game() else { return };
        let seconds = self.elapsed.as_secs();
        let mut parts = vec![format!("Deal {}", game.deal_number())];
        if game.kind() == Kind::Spider || self.settings.rules.timed {
            parts.push(clock_text(seconds));
        }
        parts.push(format!("{} moves", game.moves()));
        parts.extend(game.score(seconds).map(|s| format!("Score {s}")));
        self.ui().set_status(parts.join("   ·   ").into());
    }

    fn refresh(&self) {
        self.show_status();
        let ui = self.ui();
        let playing = self.game().filter(|g| !g.won());
        ui.set_can_undo(playing.is_some_and(|g| g.can_undo()));
        ui.set_can_finish(playing.is_some_and(|g| g.finishing_move().is_some()));
        let label = |kind| if playing.is_some_and(|g| g.kind() == kind) { "Continue" } else { "Play" };
        ui.set_klondike_button(label(Kind::Klondike).into());
        ui.set_spider_button(label(Kind::Spider).into());
    }

    fn show_statistics(&self) {
        let rows = [
            ("Klondike, draw one", "klondike1"),
            ("Klondike, draw three", "klondike3"),
            ("Spider, one suit", "spider1"),
            ("Spider, two suits", "spider2"),
            ("Spider, four suits", "spider4"),
        ];
        let rows: Vec<StatRow> = rows
            .iter()
            .map(|(name, key)| {
                let r = self.store.record(key);
                let percent = (r.won * 100).checked_div(r.played);
                StatRow {
                    name: (*name).into(),
                    played: r.played.to_string().into(),
                    won: percent.map_or("0".into(), |p| format!("{} ({p}%)", r.won)).into(),
                    streak: r.best_streak.to_string().into(),
                    time: r.best_time.map_or("–".into(), clock_text).into(),
                    score: r.best_score.map_or("–".into(), |s| s.to_string()).into(),
                }
            })
            .collect();
        self.ui().set_statistics(ModelRc::new(VecModel::from(rows)));
    }

    fn show_settings(&self) {
        let (ui, s) = (self.ui(), &self.settings);
        ui.set_draw((s.rules.draw == Draw::Three) as i32);
        ui.set_scoring(match s.rules.scoring {
            Scoring::Standard => 0,
            Scoring::Vegas => 1,
            Scoring::Off => 2,
        });
        ui.set_timed(!s.rules.timed as i32);
        ui.set_suits(match s.suits {
            Suits::One => 0,
            Suits::Two => 1,
            Suits::Four => 2,
        });
        ui.set_sound(!s.sound as i32);
        ui.set_motion(!s.animation as i32);
        ui.set_card_back(s.back as i32);
        ui.set_table_colour(s.table as i32);
        Look::get(&ui).set_table(s.table as i32);
    }

    fn read_settings(&mut self) {
        let ui = self.ui();
        let s = &mut self.settings;
        s.rules.draw = if ui.get_draw() == 1 { Draw::Three } else { Draw::One };
        s.rules.scoring = [Scoring::Standard, Scoring::Vegas, Scoring::Off][ui.get_scoring().clamp(0, 2) as usize];
        s.rules.timed = ui.get_timed() == 0;
        s.suits = [Suits::One, Suits::Two, Suits::Four][ui.get_suits().clamp(0, 2) as usize];
        s.sound = ui.get_sound() == 0;
        s.animation = ui.get_motion() == 0;
        s.table = ui.get_table_colour().clamp(0, 2) as usize;
        let back = ui.get_card_back().clamp(0, 2) as usize;
        if back != s.back {
            s.back = back;
            self.sheet = Sheet::new(self.sheet_width, back);
        }
        self.store.save_settings(&self.settings);
        Look::get(&ui).set_table(self.settings.table as i32);
        self.paint();
        self.show_status();
    }
}
