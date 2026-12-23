use lamplight_patience::app::App;
use lamplight_patience::cards::random_deal;
use lamplight_patience::game::Kind;

const USAGE: &str = "Usage: lamplight-patience [--klondike | --spider] [--deal NUMBER] [--version]";

fn main() -> Result<(), slint::PlatformError> {
    let (mut kind, mut deal) = (None, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--klondike" => kind = Some(Kind::Klondike),
            "--spider" => kind = Some(Kind::Spider),
            "--deal" => match args.next().and_then(|n| n.parse().ok()) {
                Some(number) => deal = Some(number),
                None => fail("--deal needs a number"),
            },
            "--help" | "-h" => {
                println!("{USAGE}");
                return Ok(());
            }
            "--version" => {
                println!("Lamplight Patience {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            other => fail(&format!("unknown option {other}")),
        }
    }
    let app = App::new()?;
    if kind.is_some() || deal.is_some() {
        app.controller.borrow_mut().start(kind.unwrap_or(Kind::Klondike), deal.unwrap_or_else(random_deal));
    }
    app.run()
}

fn fail(problem: &str) -> ! {
    eprintln!("{problem}\n{USAGE}");
    std::process::exit(2);
}
