//! Where everything lies on the table. Pure geometry, no user interface types.
//!
//! Both games put the columns in the middle and keep the other piles in rails at the sides,
//! which leaves the columns the full height of the window.

use crate::cards::Card;
use crate::game::{Game, Grab, Kind, PileId};

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn overlap(&self, other: &Rect) -> f32 {
        let w = (self.x + self.w).min(other.x + other.w) - self.x.max(other.x);
        let h = (self.y + self.h).min(other.y + other.h) - self.y.max(other.y);
        w.max(0.0) * h.max(0.0)
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Placed {
    pub card: Card,
    pub face_up: bool,
    pub at: Grab,
    pub x: f32,
    pub y: f32,
}

pub struct Layout {
    pub card_w: f32,
    pub card_h: f32,
    pub slots: Vec<(PileId, Rect)>,
    /// In painting order.
    pub cards: Vec<Placed>,
}

pub fn arrange(game: &dyn Game, width: f32, height: f32) -> Layout {
    let klondike = game.kind() == Kind::Klondike;
    let lanes = if klondike { 9.0 } else { 11.0 };
    let margin = 18.0;
    let tallest = (height - 2.0 * margin - 30.0) / 4.0;
    let w = ((width - 2.0 * margin) / (lanes + (lanes - 1.0) * 0.12)).min(tallest / 1.4).max(24.0);
    let h = w * 1.4;
    let gap = ((width - 2.0 * margin - lanes * w) / (lanes - 1.0)).clamp(2.0, w * 0.34);
    let left = (width - lanes * w - (lanes - 1.0) * gap) / 2.0;
    let lane = |i: usize| left + i as f32 * (w + gap);
    let bottom = height - margin;

    let mut layout = Layout { card_w: w, card_h: h, slots: vec![], cards: vec![] };
    for pile in game.piles() {
        let cards = game.cards(pile);
        let count = cards.len();
        let (x, y) = match (pile, klondike) {
            (PileId::Stock, true) => (lane(0), margin),
            (PileId::Waste, _) => (lane(0), margin + h + 20.0),
            (PileId::Home(i), true) => (lane(8), margin + i as f32 * (h + 10.0)),
            (PileId::Column(i), true) => (lane(i + 1), margin),
            (PileId::Column(i), false) => (lane(i), margin),
            (PileId::Stock, false) => (lane(10), margin),
            (PileId::Home(i), false) => {
                let first = margin + h + 20.0;
                (lane(10), first + i as f32 * ((bottom - h - first) / 7.0).min(h * 0.3))
            }
        };
        // Spider's completed runs need only one outline between them.
        if klondike || !matches!(pile, PileId::Home(1..)) {
            layout.slots.push((pile, Rect { x, y, w, h }));
        }

        let hidden = cards.iter().filter(|c| !c.face_up).count();
        let (mut down_step, mut up_step) = (h * 0.1, h * 0.235);
        if matches!(pile, PileId::Column(_)) && count > 1 {
            let downs = hidden.min(count - 1) as f32;
            let needed = downs * down_step + (count as f32 - 1.0 - downs) * up_step;
            let squeeze = ((bottom - y - h) / needed).min(1.0);
            (down_step, up_step) = (down_step * squeeze, up_step * squeeze);
        }
        let mut offset = 0.0;
        for (index, seen) in cards.into_iter().enumerate() {
            let (dx, dy) = match pile {
                PileId::Column(_) => (0.0, offset),
                PileId::Waste => (0.0, (index + game.waste_fan().max(1)).saturating_sub(count) as f32 * up_step),
                // Spider's stock shows one edge for each deal left.
                PileId::Stock if !klondike => (0.0, (index / 10) as f32 * 3.0),
                PileId::Stock => (0.0, (index / 8) as f32 * 1.5),
                PileId::Home(_) => (0.0, 0.0),
            };
            offset += if seen.face_up { up_step } else { down_step };
            layout.cards.push(Placed {
                card: seen.card,
                face_up: seen.face_up,
                at: Grab { from: pile, index },
                x: x + dx,
                y: y + dy,
            });
        }
    }
    layout
}

impl Layout {
    pub fn card_at(&self, x: f32, y: f32) -> Option<&Placed> {
        self.cards.iter().rev().find(|c| self.rect(c).contains(x, y))
    }

    pub fn slot_at(&self, x: f32, y: f32) -> Option<PileId> {
        self.slots.iter().find(|(_, r)| r.contains(x, y)).map(|s| s.0)
    }

    pub fn rect(&self, card: &Placed) -> Rect {
        Rect { x: card.x, y: card.y, w: self.card_w, h: self.card_h }
    }

    /// The top card of a pile, or its outline when it is empty.
    pub fn landing(&self, pile: PileId) -> Option<Rect> {
        let top = self.cards.iter().rev().find(|c| c.at.from == pile).map(|c| self.rect(c));
        top.or_else(|| self.slots.iter().find(|s| s.0 == pile).map(|s| s.1))
    }

    /// The area covered by a card and everything on top of it.
    pub fn span(&self, grab: Grab) -> Option<Rect> {
        let mut parts = self.cards.iter().filter(|c| c.at.from == grab.from && c.at.index >= grab.index);
        let first = self.rect(parts.next()?);
        let last = parts.next_back().map_or(first, |c| self.rect(c));
        Some(Rect { h: last.y + last.h - first.y, ..first })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::klondike::{Draw, Klondike, Rules, Scoring};
    use crate::spider::{Spider, Suits};

    #[test]
    fn everything_stays_on_the_table() {
        let mut spider = Spider::new(4, Suits::Four);
        for _ in 0..5 {
            spider.deal().unwrap();
        }
        let klondike = Klondike::new(4, Rules { draw: Draw::Three, scoring: Scoring::Off, timed: false });
        for game in [&spider as &dyn Game, &klondike] {
            for (w, h) in [(720.0, 480.0), (1180.0, 700.0), (2560.0, 1300.0), (800.0, 1400.0)] {
                let layout = arrange(game, w, h);
                for r in layout.cards.iter().map(|c| layout.rect(c)).chain(layout.slots.iter().map(|s| s.1)) {
                    assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= w && r.y + r.h <= h, "{r:?} in {w}x{h}");
                }
            }
        }
    }
}
