//! What every game offers the table, independent of any user interface.

use crate::cards::Card;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum PileId {
    Stock,
    Waste,
    /// Klondike foundations, or Spider's completed runs.
    Home(usize),
    Column(usize),
}

/// The card at `index` in `from`, together with everything on top of it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Grab {
    pub from: PileId,
    pub index: usize,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub card: Card,
    pub face_up: bool,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub flipped: bool,
    /// A card or a whole run reached its home pile.
    pub went_home: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Hint {
    Move(Grab, PileId),
    Deal,
    Nothing,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Klondike,
    Spider,
}

pub trait Game {
    fn kind(&self) -> Kind;
    fn deal_number(&self) -> u64;
    fn piles(&self) -> Vec<PileId>;
    /// Cards from bottom to top.
    fn cards(&self, pile: PileId) -> Vec<Seen>;
    /// How many waste cards are spread out.
    fn waste_fan(&self) -> usize {
        0
    }
    fn can_pick(&self, grab: Grab) -> bool;
    fn can_drop(&self, grab: Grab, to: PileId) -> bool;
    /// `None` means the move was illegal and nothing changed.
    fn play(&mut self, grab: Grab, to: PileId) -> Option<Outcome>;
    /// Turn stock cards, turn the waste over, or deal a row. The error is for the player.
    fn deal(&mut self) -> Result<Outcome, &'static str>;
    fn can_undo(&self) -> bool;
    fn undo(&mut self) -> bool;
    /// Repeat the last undone move. Any new move clears what could be redone.
    fn redo(&mut self) -> bool;
    fn restart(&mut self);
    /// Where a double-click sends the card.
    fn best_target(&self, grab: Grab) -> Option<PileId>;
    fn hint(&self) -> Hint;
    /// The most useful single move, never a deal. Playing these one after another always comes
    /// to an end: every choice makes progress that later choices do not reverse.
    fn auto_move(&self) -> Option<(Grab, PileId)>;
    /// The next step of automatic completion, once the game can no longer be lost.
    fn finishing_move(&self) -> Option<(Grab, PileId)>;
    fn won(&self) -> bool;
    fn moves(&self) -> u32;
    /// `None` when the game is played without scoring.
    fn score(&self, seconds: u64) -> Option<i64>;
    /// Statistics are kept separately for each of these.
    fn stats_key(&self) -> &'static str;
}

/// A tableau column. The face-down part always lies beneath the face-up part.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Column {
    pub down: Vec<Card>,
    pub up: Vec<Card>,
}

impl Column {
    pub fn is_empty(&self) -> bool {
        self.down.is_empty() && self.up.is_empty()
    }

    /// Turn over the top card if the face-up part has been used up.
    pub fn settle(&mut self) -> bool {
        if self.up.is_empty()
            && let Some(card) = self.down.pop()
        {
            self.up.push(card);
            return true;
        }
        false
    }

    pub fn seen(&self) -> Vec<Seen> {
        let down = self.down.iter().map(|&card| Seen { card, face_up: false });
        down.chain(self.up.iter().map(|&card| Seen { card, face_up: true })).collect()
    }

    /// Face-up cards from a whole-column index upward; `None` if that card is face down.
    pub fn tail(&self, index: usize) -> Option<&[Card]> {
        let start = index.checked_sub(self.down.len())?;
        (start < self.up.len()).then(|| &self.up[start..])
    }
}
