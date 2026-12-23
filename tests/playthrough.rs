//! Plays many whole games and checks that no card is ever lost or duplicated.

use lamplight_patience::cards::Rng;
use lamplight_patience::game::*;
use lamplight_patience::klondike::{Draw, Klondike, Rules, Scoring};
use lamplight_patience::spider::{Spider, Suits};
use std::collections::HashSet;

fn table(game: &dyn Game) -> Vec<Vec<Seen>> {
    game.piles().into_iter().map(|p| game.cards(p)).collect()
}

fn check(game: &dyn Game, size: usize) {
    let all: Vec<_> = table(game).concat();
    let unique: HashSet<_> = all.iter().map(|s| s.card).collect();
    assert_eq!((all.len(), unique.len()), (size, size));
    for pile in game.piles() {
        if matches!(pile, PileId::Column(_)) {
            assert!(game.cards(pile).last().is_none_or(|s| s.face_up), "covered column");
        }
    }
}

fn games(number: u64) -> Vec<(Box<dyn Game>, usize)> {
    let mut games: Vec<(Box<dyn Game>, usize)> = vec![];
    for draw in [Draw::One, Draw::Three] {
        for scoring in [Scoring::Standard, Scoring::Vegas, Scoring::Off] {
            games.push((Box::new(Klondike::new(number, Rules { draw, scoring, timed: true })), 52));
        }
    }
    for suits in [Suits::One, Suits::Two, Suits::Four] {
        games.push((Box::new(Spider::new(number, suits)), 104));
    }
    games
}

#[test]
fn following_hints_is_always_legal_and_can_win() {
    let mut wins = std::collections::HashMap::new();
    for number in 1..=150 {
        for (mut game, size) in games(number) {
            for _ in 0..600 {
                if game.won() {
                    break;
                }
                match game.hint() {
                    Hint::Move(grab, to) => assert!(game.play(grab, to).is_some(), "illegal hint"),
                    Hint::Deal => assert!(game.deal().is_ok(), "illegal deal hint"),
                    Hint::Nothing => break,
                }
                check(&*game, size);
            }
            *wins.entry(game.stats_key()).or_insert(0) += game.won() as u32;
        }
    }
    println!("wins by hints alone: {wins:?}");
    assert!(wins["klondike1"] > 0 && wins["klondike3"] > 0 && wins["spider1"] > 0);
}

#[test]
fn auto_moves_are_legal_single_undoable_and_never_circle() {
    let mut total = 0;
    for number in 1..=60 {
        for (mut game, size) in games(number) {
            // Deal whenever the automatic moves run out, so whole games are covered.
            for _ in 0..80 {
                let mut visited = HashSet::new();
                while let Some((grab, to)) = game.auto_move() {
                    let (before, moves, score) = (table(&*game), game.moves(), game.score(0));
                    assert!(visited.insert(format!("{before:?}")), "went in a circle");
                    assert!(game.can_drop(grab, to), "illegal automatic move");
                    let stock = game.cards(PileId::Stock).len();
                    game.play(grab, to).unwrap();
                    assert_eq!((game.moves(), game.cards(PileId::Stock).len()), (moves + 1, stock));
                    check(&*game, size);
                    let after = (table(&*game), game.score(0));
                    assert!(game.undo());
                    assert_eq!(table(&*game), before);
                    if game.kind() == Kind::Klondike {
                        assert_eq!(game.score(0), score);
                    }
                    game.play(grab, to).unwrap();
                    assert_eq!(table(&*game), after.0);
                    total += 1;
                }
                if game.won() || game.deal().is_err() {
                    break;
                }
            }
        }
    }
    assert!(total > 5000, "only {total} automatic moves were tried");
}

#[test]
fn random_play_undoes_back_to_the_deal() {
    for number in 1..=40 {
        for (mut game, size) in games(number) {
            let opening = table(&*game);
            let mut rng = Rng::new(number);
            for _ in 0..200 {
                let mut legal = vec![];
                for from in game.piles() {
                    for index in 0..game.cards(from).len() {
                        let grab = Grab { from, index };
                        legal.extend(game.piles().into_iter().filter(|&to| game.can_drop(grab, to)).map(|to| (grab, to)));
                    }
                }
                if legal.is_empty() || rng.below(4) == 0 {
                    let _ = game.deal();
                } else {
                    let (grab, to) = legal[rng.below(legal.len())];
                    game.play(grab, to).unwrap();
                }
                check(&*game, size);
            }
            let played = table(&*game);
            let points = game.score(0);
            while game.undo() {}
            assert_eq!(table(&*game), opening);
            while game.redo() {}
            assert_eq!(table(&*game), played, "redo replays everything");
            if game.kind() == Kind::Klondike {
                assert_eq!(game.score(0), points);
            }
            // A new move leaves nothing to redo.
            assert!(game.undo());
            if game.deal().is_ok() {
                assert!(!game.redo());
            }
            while game.undo() {}
            assert_eq!(table(&*game), opening);
            assert!(!game.can_undo());
            assert_ne!(played, opening);
            game.restart();
            assert_eq!((table(&*game), game.moves()), (opening, 0));
        }
    }
}
