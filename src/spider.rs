//! Spider: ten columns, two decks, one, two or four suits.

use crate::cards::{Card, Rng, Suit, deck};
use crate::game::*;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Suits {
    One,
    Two,
    Four,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct State {
    columns: [Column; 10],
    stock: Vec<Card>,
    homes: Vec<Vec<Card>>,
}

pub struct Spider {
    suits: Suits,
    number: u64,
    state: State,
    past: Vec<State>,
    /// Undone positions, most recent last.
    future: Vec<State>,
    moves: u32,
}

fn is_run(cards: &[Card]) -> bool {
    cards.windows(2).all(|w| w[0].suit == w[1].suit && w[1].rank.is_one_below(w[0].rank))
}

/// Where the movable run at the end of these cards begins.
fn run_start(cards: &[Card]) -> usize {
    (0..cards.len()).find(|&i| is_run(&cards[i..])).unwrap_or(0)
}

impl Spider {
    pub fn new(number: u64, suits: Suits) -> Self {
        let mut stock = match suits {
            Suits::One => deck(&[Suit::Spades], 8),
            Suits::Two => deck(&[Suit::Spades, Suit::Hearts], 4),
            Suits::Four => deck(&Suit::ALL, 2),
        };
        Rng::new(number).shuffle(&mut stock);
        let mut columns: [Column; 10] = Default::default();
        for (i, column) in columns.iter_mut().enumerate() {
            column.down = stock.split_off(stock.len() - if i < 4 { 6 } else { 5 });
            column.settle();
        }
        Spider { suits, number, state: State { columns, stock, homes: vec![] }, past: vec![], future: vec![], moves: 0 }
    }

    fn remember(&mut self) {
        self.past.push(self.state.clone());
        self.future.clear();
        self.moves += 1;
    }

    /// Lift a finished king-to-ace run off a column.
    fn collect(&mut self, column: usize, outcome: &mut Outcome) {
        let column = &mut self.state.columns[column];
        if let Some(start) = column.up.len().checked_sub(13)
            && is_run(&column.up[start..])
        {
            self.state.homes.push(column.up.split_off(start));
            outcome.went_home = true;
            outcome.flipped |= column.settle();
        }
    }
}

impl Game for Spider {
    fn kind(&self) -> Kind {
        Kind::Spider
    }

    fn deal_number(&self) -> u64 {
        self.number
    }

    fn piles(&self) -> Vec<PileId> {
        let mut piles = vec![PileId::Stock];
        piles.extend((0..8).map(PileId::Home));
        piles.extend((0..10).map(PileId::Column));
        piles
    }

    fn cards(&self, pile: PileId) -> Vec<Seen> {
        let all = |cards: &[Card], face_up| cards.iter().map(|&card| Seen { card, face_up }).collect();
        match pile {
            PileId::Stock => all(&self.state.stock, false),
            PileId::Waste => vec![],
            PileId::Home(i) => self.state.homes.get(i).map_or(vec![], |run| all(run, true)),
            PileId::Column(i) => self.state.columns[i].seen(),
        }
    }

    fn can_pick(&self, grab: Grab) -> bool {
        let PileId::Column(i) = grab.from else { return false };
        self.state.columns.get(i).and_then(|c| c.tail(grab.index)).is_some_and(is_run)
    }

    fn can_drop(&self, grab: Grab, to: PileId) -> bool {
        let (PileId::Column(from), PileId::Column(to)) = (grab.from, to) else { return false };
        if from == to || to >= 10 || !self.can_pick(grab) {
            return false;
        }
        let first = self.state.columns[from].tail(grab.index).expect("can_pick checked this")[0];
        self.state.columns[to].up.last().is_none_or(|top| first.rank.is_one_below(top.rank))
    }

    fn play(&mut self, grab: Grab, to: PileId) -> Option<Outcome> {
        if !self.can_drop(grab, to) {
            return None;
        }
        let (PileId::Column(from), PileId::Column(to)) = (grab.from, to) else { return None };
        self.remember();
        let source = &mut self.state.columns[from];
        let cards = source.up.split_off(grab.index - source.down.len());
        let mut outcome = Outcome { flipped: source.settle(), went_home: false };
        self.state.columns[to].up.extend(cards);
        self.collect(to, &mut outcome);
        Some(outcome)
    }

    fn deal(&mut self) -> Result<Outcome, &'static str> {
        if self.state.stock.is_empty() {
            return Err("The stock is empty.");
        }
        if self.state.columns.iter().any(Column::is_empty) {
            return Err("Put a card in every empty column before dealing.");
        }
        self.remember();
        let mut outcome = Outcome::default();
        for i in 0..10 {
            self.state.columns[i].up.extend(self.state.stock.pop());
            self.collect(i, &mut outcome);
        }
        Ok(outcome)
    }

    fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    fn undo(&mut self) -> bool {
        let Some(state) = self.past.pop() else { return false };
        self.future.push(std::mem::replace(&mut self.state, state));
        self.moves += 1;
        true
    }

    fn redo(&mut self) -> bool {
        let Some(state) = self.future.pop() else { return false };
        self.past.push(std::mem::replace(&mut self.state, state));
        self.moves += 1;
        true
    }

    fn restart(&mut self) {
        *self = Spider::new(self.number, self.suits);
    }

    fn best_target(&self, grab: Grab) -> Option<PileId> {
        let PileId::Column(from) = grab.from else { return None };
        let suit = self.state.columns.get(from)?.tail(grab.index)?[0].suit;
        (0..10)
            .filter(|&i| self.can_drop(grab, PileId::Column(i)))
            .min_by_key(|&i| match self.state.columns[i].up.last() {
                Some(top) if top.suit == suit => 0,
                Some(_) => 1,
                None => 2,
            })
            .map(PileId::Column)
    }

    fn hint(&self) -> Hint {
        let mut best: Option<(i32, Grab, PileId)> = None;
        for from in 0..10 {
            let column = &self.state.columns[from];
            if column.up.is_empty() {
                continue;
            }
            let start = run_start(&column.up);
            let run = &column.up[start..];
            let grab = Grab { from: PileId::Column(from), index: column.down.len() + start };
            let parent = start.checked_sub(1).map(|p| column.up[p]);
            let on_sequence = parent.is_some_and(|p| run[0].rank.is_one_below(p.rank));
            let uncovers = start == 0 && !column.down.is_empty();
            let empties = start == 0 && column.down.is_empty();
            for to in (0..10).filter(|&to| self.can_drop(grab, PileId::Column(to))) {
                let value = match self.state.columns[to].up.last() {
                    Some(top) if top.suit == run[0].suit => 100 + run.len() as i32,
                    // Swapping one off-suit parent for another gains nothing.
                    Some(_) if on_sequence => continue,
                    Some(_) => 40 + 20 * uncovers as i32 + 30 * empties as i32 - run.len() as i32,
                    None if empties => continue,
                    None => 10 + 10 * uncovers as i32 + run.len() as i32 - 5 * on_sequence as i32,
                };
                if best.is_none_or(|(v, ..)| value > v) {
                    best = Some((value, grab, PileId::Column(to)));
                }
            }
        }
        match best {
            Some((_, grab, to)) => Hint::Move(grab, to),
            None if self.state.stock.is_empty() => Hint::Nothing,
            None if !self.state.columns.iter().any(Column::is_empty) => Hint::Deal,
            None => {
                // Every column is a single run but a space blocks the deal: split one to fill it.
                let to = self.state.columns.iter().position(Column::is_empty).expect("checked above");
                let from = (0..10).find(|&i| self.state.columns[i].up.len() > 1);
                from.map_or(Hint::Nothing, |i| {
                    let index = self.state.columns[i].down.len() + self.state.columns[i].up.len() - 1;
                    Hint::Move(Grab { from: PileId::Column(i), index }, PileId::Column(to))
                })
            }
        }
    }

    fn auto_move(&self) -> Option<(Grab, PileId)> {
        let mut best: Option<((u8, usize), Grab, PileId)> = None;
        for from in 0..10 {
            let column = &self.state.columns[from];
            let start = run_start(&column.up);
            let source_run = column.up.len() - start;
            for split in start..column.up.len() {
                let grab = Grab { from: PileId::Column(from), index: column.down.len() + split };
                let first = column.up[split];
                let moved = column.up.len() - split;
                let whole = split == start;
                let on_sequence = split > 0 && first.rank.is_one_below(column.up[split - 1].rank);
                let uncovers = split == 0 && !column.down.is_empty();
                let empties = split == 0 && column.down.is_empty();
                for to in (0..10).filter(|&to| self.can_drop(grab, PileId::Column(to))) {
                    let target = &self.state.columns[to].up;
                    let joined = match target.last() {
                        Some(top) if top.suit == first.suit => moved + target.len() - run_start(target),
                        _ => moved,
                    };
                    let extends = joined > moved && joined > source_run;
                    // (priority, tie-break). Anything not listed gains nothing or undoes progress.
                    let value = if joined == 13 && moved < 13 {
                        (6, 0)
                    } else if uncovers && !target.is_empty() {
                        (5, if joined > moved { 100 } else { 50 - column.down.len() })
                    } else if extends {
                        (4, joined)
                    } else if !whole {
                        continue;
                    } else if empties && !target.is_empty() {
                        (3, 0)
                    } else if !on_sequence && split > 0 && !target.is_empty() {
                        (2, moved)
                    } else if uncovers || (!on_sequence && split > 0) {
                        // Spends an empty column, so it comes last.
                        (1, 50 * uncovers as usize + moved)
                    } else {
                        continue;
                    };
                    if best.is_none_or(|(v, ..)| value > v) {
                        best = Some((value, grab, PileId::Column(to)));
                    }
                }
            }
        }
        best.map(|(_, grab, to)| (grab, to))
    }

    fn finishing_move(&self) -> Option<(Grab, PileId)> {
        None
    }

    fn won(&self) -> bool {
        self.state.homes.len() == 8
    }

    fn moves(&self) -> u32 {
        self.moves
    }

    fn score(&self, _seconds: u64) -> Option<i64> {
        Some((500 - self.moves as i64 + 100 * self.state.homes.len() as i64).max(0))
    }

    fn stats_key(&self) -> &'static str {
        match self.suits {
            Suits::One => "spider1",
            Suits::Two => "spider2",
            Suits::Four => "spider4",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::Rank;

    fn run(suit: Suit, high: u8, low: u8) -> Vec<Card> {
        (low..=high).rev().map(|r| Card { suit, rank: Rank::all().nth(r as usize - 1).unwrap(), copy: 0 }).collect()
    }

    fn at(column: usize, index: usize) -> Grab {
        Grab { from: PileId::Column(column), index }
    }

    #[test]
    fn opening_deal() {
        for (suits, distinct) in [(Suits::One, 1), (Suits::Two, 2), (Suits::Four, 4)] {
            let game = Spider::new(5, suits);
            let sizes: Vec<_> = game.state.columns.iter().map(|c| c.down.len() + c.up.len()).collect();
            assert_eq!(sizes, [6, 6, 6, 6, 5, 5, 5, 5, 5, 5]);
            assert_eq!(game.state.stock.len(), 50);
            let seen: std::collections::HashSet<_> =
                game.piles().iter().flat_map(|&p| game.cards(p)).map(|s| s.card.suit).collect();
            assert_eq!(seen.len(), distinct);
        }
    }

    #[test]
    fn only_suited_runs_move_together() {
        let mut game = Spider::new(1, Suits::Four);
        game.state.columns = Default::default();
        game.state.columns[0].up = [run(Suit::Hearts, 7, 6), run(Suit::Spades, 5, 4)].concat();
        game.state.columns[1].up = run(Suit::Clubs, 6, 6);
        game.state.columns[2].up = run(Suit::Clubs, 8, 8);
        assert!(!game.can_pick(at(0, 0)));
        assert!(game.can_pick(at(0, 2)));
        assert!(game.can_drop(at(0, 2), PileId::Column(1)), "any suit may be built on");
        assert!(!game.can_drop(at(0, 2), PileId::Column(2)));
        assert!(game.can_drop(at(0, 2), PileId::Column(9)), "anything fills a space");
    }

    #[test]
    fn full_run_goes_home_and_undo_brings_it_back() {
        let mut game = Spider::new(1, Suits::One);
        game.state.columns = Default::default();
        game.state.columns[0].down = run(Suit::Spades, 9, 9);
        game.state.columns[0].up = run(Suit::Spades, 13, 2);
        game.state.columns[1].up = run(Suit::Spades, 1, 1);
        let before = game.state.clone();
        let out = game.play(at(1, 0), PileId::Column(0)).unwrap();
        assert!(out.went_home && out.flipped);
        assert_eq!(game.state.columns[0].up, run(Suit::Spades, 9, 9));
        assert_eq!(game.score(0), Some(599));
        assert!(game.undo());
        assert_eq!(game.state, before);
        assert_eq!(game.score(0), Some(498), "undo costs a move");
    }

    #[test]
    fn auto_move_follows_its_priorities() {
        let mut game = Spider::new(1, Suits::Four);
        game.state.columns = Default::default();
        for column in &mut game.state.columns[5..] {
            column.up = run(Suit::Clubs, 13, 13);
        }
        // Only the last four cards of the run in column 1 are needed to finish column 0.
        game.state.columns[0].up = run(Suit::Spades, 13, 5);
        game.state.columns[1].up = run(Suit::Spades, 6, 1);
        game.state.columns[2] = Column { down: run(Suit::Clubs, 2, 2), up: run(Suit::Hearts, 9, 9) };
        game.state.columns[3].up = run(Suit::Diamonds, 10, 10);
        game.state.columns[4].up = run(Suit::Diamonds, 9, 8);
        let (grab, to) = game.auto_move().unwrap();
        assert_eq!((grab, to), (at(1, 2), PileId::Column(0)), "finish a run");
        assert!(game.play(grab, to).unwrap().went_home);
        let (grab, to) = game.auto_move().unwrap();
        assert_eq!((grab, to), (at(2, 1), PileId::Column(3)), "uncover a card");
        game.state.columns[2] = Column::default();
        assert_eq!(game.auto_move(), Some((at(4, 0), PileId::Column(3))), "lengthen a suited run");
        for column in &mut game.state.columns {
            column.up = run(Suit::Clubs, 13, 13);
        }
        assert_eq!(game.hint(), Hint::Deal);
        assert_eq!(game.auto_move(), None, "never deals");
    }

    #[test]
    fn dealing_needs_every_column_filled() {
        let mut game = Spider::new(1, Suits::Two);
        let spare = std::mem::take(&mut game.state.columns[3]);
        assert!(game.deal().is_err());
        game.state.columns[3] = spare;
        for left in [40, 30, 20, 10, 0] {
            game.deal().unwrap();
            assert_eq!(game.state.stock.len(), left);
        }
        assert!(game.deal().is_err());
    }
}
