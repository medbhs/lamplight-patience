//! Klondike: seven columns, four foundations, draw one or three.

use crate::cards::{Card, Rank, Rng, Suit, deck};
use crate::game::*;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Draw {
    One,
    Three,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Scoring {
    Standard,
    Vegas,
    Off,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub draw: Draw,
    pub scoring: Scoring,
    pub timed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct State {
    stock: Vec<Card>,
    waste: Vec<Card>,
    fan: usize,
    homes: [Vec<Card>; 4],
    columns: [Column; 7],
    /// Completed passes through the stock.
    passes: u32,
    points: i64,
}

pub struct Klondike {
    rules: Rules,
    number: u64,
    state: State,
    past: Vec<State>,
    /// Undone positions, most recent last.
    future: Vec<State>,
    moves: u32,
}

impl Klondike {
    pub fn new(number: u64, rules: Rules) -> Self {
        let mut stock = deck(&Suit::ALL, 1);
        Rng::new(number).shuffle(&mut stock);
        let mut columns: [Column; 7] = Default::default();
        for (i, column) in columns.iter_mut().enumerate() {
            column.down = stock.split_off(stock.len() - (i + 1));
            column.settle();
        }
        let points = if rules.scoring == Scoring::Vegas { -52 } else { 0 };
        let state = State { stock, waste: vec![], fan: 0, homes: Default::default(), columns, passes: 0, points };
        Klondike { rules, number, state, past: vec![], future: vec![], moves: 0 }
    }

    fn grabbed(&self, grab: Grab) -> Option<&[Card]> {
        let last = |pile: &'_ Vec<Card>| !pile.is_empty() && grab.index + 1 == pile.len();
        match grab.from {
            PileId::Waste if last(&self.state.waste) => Some(&self.state.waste[grab.index..]),
            PileId::Home(i) if last(self.state.homes.get(i)?) => Some(&self.state.homes[i][grab.index..]),
            // Face-up cards in a Klondike column always form a valid run.
            PileId::Column(i) => self.state.columns.get(i)?.tail(grab.index),
            _ => None,
        }
    }

    fn fits_home(&self, card: Card, home: usize) -> bool {
        match self.state.homes[home].last() {
            Some(top) => top.suit == card.suit && top.rank.is_one_below(card.rank),
            None => card.rank == Rank::ACE,
        }
    }

    fn home_for(&self, card: Card) -> Option<PileId> {
        (0..4).find(|&i| self.fits_home(card, i)).map(PileId::Home)
    }

    fn fits_column(&self, card: Card, column: usize) -> bool {
        let column = &self.state.columns[column];
        match column.up.last() {
            Some(top) => top.suit.is_warm() != card.suit.is_warm() && card.rank.is_one_below(top.rank),
            None => column.is_empty() && card.rank == Rank::KING,
        }
    }

    fn column_for(&self, card: Card) -> Option<PileId> {
        let fits = |&i: &usize| self.fits_column(card, i);
        // Prefer building on a card over spending an empty column.
        let built = (0..7).filter(|&i| !self.state.columns[i].is_empty()).find(fits);
        built.or_else(|| (0..7).find(fits)).map(PileId::Column)
    }

    /// Sending this card home cannot strand a card that might have been built on it.
    fn is_safe_home(&self, card: Card) -> bool {
        let height = |suit| self.state.homes.iter().find(|h| h.first().is_some_and(|c| c.suit == suit)).map_or(0, Vec::len);
        let mut opposite = Suit::ALL.into_iter().filter(|s| s.is_warm() != card.suit.is_warm());
        card.rank.number() <= 2 || opposite.all(|s| height(s) + 1 >= card.rank.number() as usize)
    }

    fn may_recycle(&self) -> bool {
        match (self.rules.scoring, self.rules.draw) {
            (Scoring::Vegas, Draw::One) => false,
            (Scoring::Vegas, Draw::Three) => self.state.passes < 2,
            _ => true,
        }
    }

    fn remember(&mut self) {
        self.past.push(self.state.clone());
        self.future.clear();
        self.moves += 1;
    }

    fn award(&mut self, standard: i64, vegas: i64) {
        self.state.points = match self.rules.scoring {
            Scoring::Standard => (self.state.points + standard).max(0),
            Scoring::Vegas => self.state.points + vegas,
            Scoring::Off => 0,
        };
    }

    /// Would going through the stock turn up a card that can be played?
    fn stock_can_help(&self) -> bool {
        let mut ahead = Klondike {
            rules: self.rules,
            number: self.number,
            state: self.state.clone(),
            past: vec![],
            future: vec![],
            moves: 0,
        };
        for _ in 0..60 {
            if ahead.deal().is_err() {
                return false;
            }
            if let Some(&card) = ahead.state.waste.last()
                && (ahead.home_for(card).is_some() || ahead.column_for(card).is_some())
            {
                return true;
            }
        }
        false
    }
}

impl Game for Klondike {
    fn kind(&self) -> Kind {
        Kind::Klondike
    }

    fn deal_number(&self) -> u64 {
        self.number
    }

    fn piles(&self) -> Vec<PileId> {
        let mut piles = vec![PileId::Stock, PileId::Waste];
        piles.extend((0..4).map(PileId::Home));
        piles.extend((0..7).map(PileId::Column));
        piles
    }

    fn cards(&self, pile: PileId) -> Vec<Seen> {
        let all = |cards: &[Card], face_up| cards.iter().map(|&card| Seen { card, face_up }).collect();
        match pile {
            PileId::Stock => all(&self.state.stock, false),
            PileId::Waste => all(&self.state.waste, true),
            PileId::Home(i) => all(&self.state.homes[i], true),
            PileId::Column(i) => self.state.columns[i].seen(),
        }
    }

    fn waste_fan(&self) -> usize {
        self.state.fan
    }

    fn can_pick(&self, grab: Grab) -> bool {
        self.grabbed(grab).is_some()
    }

    fn can_drop(&self, grab: Grab, to: PileId) -> bool {
        let Some(cards) = self.grabbed(grab) else { return false };
        grab.from != to
            && match to {
                PileId::Home(i) => i < 4 && cards.len() == 1 && self.fits_home(cards[0], i),
                PileId::Column(i) => i < 7 && self.fits_column(cards[0], i),
                _ => false,
            }
    }

    fn play(&mut self, grab: Grab, to: PileId) -> Option<Outcome> {
        if !self.can_drop(grab, to) {
            return None;
        }
        self.remember();
        let mut outcome = Outcome::default();
        let cards = match grab.from {
            PileId::Waste => {
                self.state.fan = self.state.fan.saturating_sub(1).max(1).min(self.state.waste.len() - 1);
                self.state.waste.split_off(grab.index)
            }
            PileId::Home(i) => self.state.homes[i].split_off(grab.index),
            PileId::Column(i) => {
                let column = &mut self.state.columns[i];
                let cards = column.up.split_off(grab.index - column.down.len());
                outcome.flipped = column.settle();
                cards
            }
            PileId::Stock => unreachable!("the stock is never picked up"),
        };
        match (grab.from, to) {
            (PileId::Home(_), PileId::Column(_)) => self.award(-15, -5),
            (PileId::Home(_), _) => {}
            (_, PileId::Home(_)) => self.award(10, 5),
            (PileId::Waste, _) => self.award(5, 0),
            _ => {}
        }
        if outcome.flipped {
            self.award(5, 0);
        }
        match to {
            PileId::Home(i) => {
                self.state.homes[i].extend(cards);
                outcome.went_home = true;
            }
            PileId::Column(i) => self.state.columns[i].up.extend(cards),
            _ => unreachable!("can_drop allows only homes and columns"),
        }
        Some(outcome)
    }

    fn deal(&mut self) -> Result<Outcome, &'static str> {
        if self.state.stock.is_empty() {
            if self.state.waste.is_empty() {
                return Err("The stock is empty.");
            }
            if !self.may_recycle() {
                return Err("No more passes through the stock in Vegas scoring.");
            }
            self.remember();
            self.state.stock = std::mem::take(&mut self.state.waste);
            self.state.stock.reverse();
            self.state.fan = 0;
            self.state.passes += 1;
            match self.rules.draw {
                Draw::One => self.award(-100, 0),
                Draw::Three if self.state.passes >= 3 => self.award(-20, 0),
                Draw::Three => {}
            }
        } else {
            self.remember();
            let want = if self.rules.draw == Draw::One { 1 } else { 3 };
            let count = want.min(self.state.stock.len());
            for _ in 0..count {
                self.state.waste.extend(self.state.stock.pop());
            }
            self.state.fan = count;
        }
        Ok(Outcome::default())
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
        *self = Klondike::new(self.number, self.rules);
    }

    fn best_target(&self, grab: Grab) -> Option<PileId> {
        let cards = self.grabbed(grab)?;
        if matches!(grab.from, PileId::Home(_)) {
            return None;
        }
        let home = if cards.len() == 1 { self.home_for(cards[0]) } else { None };
        home.or_else(|| self.column_for(cards[0]).filter(|&to| to != grab.from))
    }

    fn hint(&self) -> Hint {
        let columns = &self.state.columns;
        let top = |i: usize| columns[i].up.last().map(|&c| (c, columns[i].down.len() + columns[i].up.len() - 1));

        for i in 0..7 {
            if let Some((card, index)) = top(i)
                && let Some(home) = self.home_for(card)
            {
                return Hint::Move(Grab { from: PileId::Column(i), index }, home);
            }
        }
        let waste = self.state.waste.last().map(|&c| (c, Grab { from: PileId::Waste, index: self.state.waste.len() - 1 }));
        if let Some((card, grab)) = waste
            && let Some(home) = self.home_for(card)
        {
            return Hint::Move(grab, home);
        }
        // Whole runs that uncover a face-down card, deepest column first.
        let mut order: Vec<usize> = (0..7).filter(|&i| !columns[i].down.is_empty()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(columns[i].down.len()));
        for i in order {
            if let Some(to) = self.column_for(columns[i].up[0]) {
                return Hint::Move(Grab { from: PileId::Column(i), index: columns[i].down.len() }, to);
            }
        }
        if let Some((card, grab)) = waste
            && let Some(to) = self.column_for(card)
        {
            return Hint::Move(grab, to);
        }
        // Emptying a column helps only if a king is waiting for the space.
        let king_waits = columns.iter().any(|c| !c.down.is_empty() && c.up[0].rank == Rank::KING)
            || self.state.waste.iter().chain(&self.state.stock).any(|c| c.rank == Rank::KING);
        for (i, column) in columns.iter().enumerate() {
            if column.up.is_empty() {
                continue;
            }
            if king_waits
                && column.down.is_empty()
                && column.up[0].rank != Rank::KING
                && let Some(to) = self.column_for(column.up[0])
            {
                return Hint::Move(Grab { from: PileId::Column(i), index: 0 }, to);
            }
            // Split a run when that frees a card for its foundation.
            for split in 1..column.up.len() {
                if self.home_for(column.up[split - 1]).is_some()
                    && let Some(to) = self.column_for(column.up[split])
                {
                    return Hint::Move(Grab { from: PileId::Column(i), index: column.down.len() + split }, to);
                }
            }
        }
        if self.stock_can_help() { Hint::Deal } else { Hint::Nothing }
    }

    fn auto_move(&self) -> Option<(Grab, PileId)> {
        let columns = &self.state.columns;
        let tops = (0..7).map(PileId::Column).chain([PileId::Waste]).filter_map(|from| {
            let cards = self.cards(from);
            Some((cards.last()?.card, Grab { from, index: cards.len() - 1 }))
        });
        let homeward: Vec<_> = tops.filter_map(|(card, grab)| Some((card, grab, self.home_for(card)?))).collect();
        // 1. Safe foundation moves.
        if let Some(&(_, grab, to)) = homeward.iter().find(|m| self.is_safe_home(m.0)) {
            return Some((grab, to));
        }
        // 2. Moves that turn over a card: whole runs first, deepest column first.
        let mut order: Vec<usize> = (0..7).filter(|&i| !columns[i].down.is_empty()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(columns[i].down.len()));
        for i in order {
            let grab = Grab { from: PileId::Column(i), index: columns[i].down.len() };
            if let Some(to) = self.column_for(columns[i].up[0]) {
                return Some((grab, to));
            }
            if let Some(&(_, grab, to)) = homeward.iter().find(|m| m.1 == grab) {
                return Some((grab, to));
            }
        }
        // 3 and 4. The hint already ranks the rest: other foundation moves, playing the waste
        // card, then rearrangements that open a column or free a card for its foundation.
        match self.hint() {
            Hint::Move(grab, to) => Some((grab, to)),
            Hint::Deal | Hint::Nothing => None,
        }
    }

    fn finishing_move(&self) -> Option<(Grab, PileId)> {
        let open =
            self.state.stock.is_empty() && self.state.waste.is_empty() && self.state.columns.iter().all(|c| c.down.is_empty());
        if !open {
            return None;
        }
        self.state.columns.iter().enumerate().find_map(|(i, column)| {
            let home = self.home_for(*column.up.last()?)?;
            Some((Grab { from: PileId::Column(i), index: column.up.len() - 1 }, home))
        })
    }

    fn won(&self) -> bool {
        self.state.homes.iter().all(|h| h.len() == 13)
    }

    fn moves(&self) -> u32 {
        self.moves
    }

    fn score(&self, seconds: u64) -> Option<i64> {
        let points = self.state.points;
        match self.rules.scoring {
            Scoring::Off => None,
            Scoring::Vegas => Some(points),
            Scoring::Standard if !self.rules.timed => Some(points),
            Scoring::Standard => {
                let bonus = if self.won() && seconds >= 30 { 700_000 / seconds as i64 } else { 0 };
                Some((points - (seconds / 10) as i64 * 2).max(0) + bonus)
            }
        }
    }

    fn stats_key(&self) -> &'static str {
        match self.rules.draw {
            Draw::One => "klondike1",
            Draw::Three => "klondike3",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: Rules = Rules { draw: Draw::One, scoring: Scoring::Standard, timed: true };

    fn card(suit: Suit, rank: u8) -> Card {
        Card { suit, rank: Rank::all().nth(rank as usize - 1).unwrap(), copy: 0 }
    }

    fn bare(rules: Rules) -> Klondike {
        let mut game = Klondike::new(1, rules);
        game.state.stock.clear();
        game.state.columns = Default::default();
        game
    }

    #[test]
    fn opening_deal() {
        let game = Klondike::new(7, RULES);
        assert_eq!(game.state.stock.len(), 24);
        for (i, column) in game.state.columns.iter().enumerate() {
            assert_eq!((column.down.len(), column.up.len()), (i, 1));
        }
        assert_eq!(game.state, Klondike::new(7, RULES).state);
        assert_ne!(game.state, Klondike::new(8, RULES).state);
    }

    #[test]
    fn columns_build_down_in_alternating_colours() {
        let mut game = bare(RULES);
        game.state.columns[0].up = vec![card(Suit::Spades, 8)];
        game.state.columns[1].up = vec![card(Suit::Hearts, 7)];
        game.state.columns[2].up = vec![card(Suit::Clubs, 7)];
        game.state.columns[3].up = vec![card(Suit::Hearts, 13)];
        let grab = |i| Grab { from: PileId::Column(i), index: 0 };
        assert!(game.can_drop(grab(1), PileId::Column(0)));
        assert!(!game.can_drop(grab(2), PileId::Column(0)), "same colour");
        assert!(!game.can_drop(grab(0), PileId::Column(1)), "wrong direction");
        assert!(!game.can_drop(grab(1), PileId::Column(4)), "only kings fill a space");
        assert!(game.can_drop(grab(3), PileId::Column(4)));
        assert!(!game.can_drop(grab(1), PileId::Home(0)), "foundations start with an ace");
        assert_eq!(game.play(grab(2), PileId::Column(0)), None);
        assert_eq!(game.moves(), 0);
    }

    #[test]
    fn foundations_build_up_in_suit_and_score() {
        let mut game = bare(RULES);
        game.state.columns[0].up = vec![card(Suit::Hearts, 2), card(Suit::Spades, 1)];
        game.state.columns[1].down = vec![card(Suit::Clubs, 9)];
        game.state.columns[1].up = vec![card(Suit::Hearts, 1)];
        assert!(!game.can_drop(Grab { from: PileId::Column(0), index: 0 }, PileId::Home(0)));
        let out = game.play(Grab { from: PileId::Column(1), index: 1 }, PileId::Home(2)).unwrap();
        assert!(out.flipped && out.went_home);
        assert_eq!(game.score(0), Some(15));
        game.play(Grab { from: PileId::Column(0), index: 1 }, PileId::Home(0)).unwrap();
        assert!(!game.can_drop(Grab { from: PileId::Column(0), index: 0 }, PileId::Home(0)));
        game.play(Grab { from: PileId::Column(0), index: 0 }, PileId::Home(2)).unwrap();
        assert_eq!(game.score(25), Some(31));
    }

    #[test]
    fn draw_three_turns_and_recycles_in_order() {
        let mut game = Klondike::new(3, Rules { draw: Draw::Three, ..RULES });
        let start = game.state.stock.clone();
        for _ in 0..8 {
            game.deal().unwrap();
            assert_eq!(game.waste_fan(), 3);
        }
        assert!(game.state.stock.is_empty());
        game.deal().unwrap();
        assert_eq!(game.state.stock, start);
    }

    #[test]
    fn vegas_limits_passes() {
        for (draw, passes) in [(Draw::One, 1), (Draw::Three, 3)] {
            let mut game = Klondike::new(3, Rules { draw, scoring: Scoring::Vegas, timed: false });
            assert_eq!(game.score(0), Some(-52));
            for pass in 1..=passes {
                while !game.state.stock.is_empty() {
                    game.deal().unwrap();
                }
                assert_eq!(game.deal().is_ok(), pass < passes);
            }
        }
    }

    #[test]
    fn auto_move_follows_its_priorities() {
        let column = |i, index| Grab { from: PileId::Column(i), index };
        let mut game = bare(RULES);
        game.state.columns[0] = Column { down: vec![card(Suit::Clubs, 9)], up: vec![card(Suit::Hearts, 7)] };
        game.state.columns[1].up = vec![card(Suit::Spades, 8)];
        game.state.columns[2].up = vec![card(Suit::Clubs, 1)];
        assert_eq!(game.auto_move(), Some((column(2, 0), PileId::Home(0))), "a safe foundation move first");
        game.state.columns[2] = Column::default();
        // The spade three could go home, but red twos are still out, so uncovering comes first.
        game.state.homes[0] = vec![card(Suit::Spades, 1), card(Suit::Spades, 2)];
        game.state.columns[3].up = vec![card(Suit::Spades, 3)];
        assert_eq!(game.auto_move(), Some((column(0, 1), PileId::Column(1))), "then uncovering a card");
        game.state.columns[0] = Column::default();
        assert_eq!(game.auto_move(), Some((column(3, 0), PileId::Home(0))), "then other foundation moves");
        game.state.columns[3] = Column::default();
        game.state.stock = vec![card(Suit::Hearts, 7)];
        assert_eq!(game.hint(), Hint::Deal);
        assert_eq!(game.auto_move(), None, "never deals");
    }

    #[test]
    fn finishing_moves_complete_an_open_game() {
        let mut game = bare(RULES);
        for (i, pair) in [
            (Suit::Spades, Suit::Hearts),
            (Suit::Hearts, Suit::Spades),
            (Suit::Clubs, Suit::Diamonds),
            (Suit::Diamonds, Suit::Clubs),
        ]
        .iter()
        .enumerate()
        {
            game.state.columns[i].up = (1..=13).rev().map(|r| card(if r % 2 == 1 { pair.0 } else { pair.1 }, r)).collect();
        }
        let mut steps = 0;
        while let Some((grab, to)) = game.finishing_move() {
            game.play(grab, to).unwrap();
            steps += 1;
        }
        assert_eq!(steps, 52);
        assert!(game.won());
        assert_eq!(game.score(100), Some(520 - 20 + 7000));
    }
}
