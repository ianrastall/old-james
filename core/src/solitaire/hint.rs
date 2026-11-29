//! Which legal move to suggest, and why. Moves are ranked by kind; the best
//! kind available is the hint.

use super::{CELL, COLUMN, Empty, FOUNDATION, Foundations, Game, Move, Stock, WASTE};

/// Kinds of move, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Foundation,
    Uncover,
    InSuit,
    FromWaste,
    FromCell,
    Build,
    Draw,
    Split,
    Other,
    FromFoundation,
}

impl Game {
    fn kind(&self, action: Move) -> Kind {
        let Move::Transfer { from, start, to } = action else {
            return Kind::Draw;
        };
        if (FOUNDATION..CELL).contains(&from) {
            return Kind::FromFoundation;
        }
        if (FOUNDATION..CELL).contains(&to) {
            return Kind::Foundation;
        }
        if from >= COLUMN {
            let source = &self.columns[(from - COLUMN) as usize];
            if start > 0 && start == source.first_up {
                return Kind::Uncover;
            }
        }
        if to >= COLUMN {
            let destination = &self.columns[(to - COLUMN) as usize];
            if matches!(self.rules.foundations, Foundations::Runs { .. }) && from >= COLUMN {
                let card = self.columns[(from - COLUMN) as usize].cards[start];
                if destination
                    .cards
                    .last()
                    .is_some_and(|top| top.suit == card.suit)
                {
                    return Kind::InSuit;
                }
            }
            if from == WASTE {
                return Kind::FromWaste;
            }
            if (CELL..COLUMN).contains(&from) {
                return Kind::FromCell;
            }
            if !destination.cards.is_empty() {
                return Kind::Build;
            }
            if start > 0 || self.rules.empty == Empty::Refill {
                return Kind::Split;
            }
        }
        Kind::Other
    }

    pub fn hint_priority(&self, action: Move) -> u8 {
        self.kind(action) as u8
    }

    /// Why the hint chose this move over the others available.
    pub fn hint_reason(&self, action: Move) -> String {
        let column = |id: u32| (id - COLUMN + 1) as usize;
        match (self.kind(action), action) {
            (Kind::Foundation, _) => {
                "Moving a card to a foundation comes first: it brings the game closer to being won."
                    .into()
            }
            (Kind::Uncover, Move::Transfer { from, .. }) => format!(
                "It uncovers the face-down card in column {}. Turning over hidden cards comes next after foundation moves.",
                column(from)
            ),
            (Kind::InSuit, _) => {
                "It builds in one suit. Only a run from king down to ace in one suit leaves the table, so same-suit builds come before mixed ones."
                    .into()
            }
            (Kind::FromWaste, _) => {
                "It plays the top card of the waste, which makes the card beneath it available."
                    .into()
            }
            (Kind::FromCell, Move::Transfer { from, .. }) => format!(
                "It empties free cell {}, which leaves room for a later move.",
                from - CELL + 1
            ),
            (Kind::Build, _) => {
                "No card can go to a foundation, uncover a face-down card, or come from the waste or a free cell. This builds on another column, which may open a move."
                    .into()
            }
            (Kind::Draw, _) => {
                let next = match self.rules.stock {
                    Stock::Row => "deal a new row",
                    _ if self.stock.is_empty() => "go through the stock again",
                    _ => "take new cards from the stock",
                };
                format!(
                    "No card can go to a foundation, uncover a face-down card or build on a column, so {next}."
                )
            }
            (Kind::Split, Move::Transfer { from, start, .. }) if start > 0 => {
                let above = self.columns[(from - COLUMN) as usize].cards[start - 1];
                format!(
                    "It uses an empty column to free the {}. Nothing better is available.",
                    above.name()
                )
            }
            (Kind::Split, _) => {
                "Emptying this column lets it be filled at once from the waste or the stock. Nothing better is available."
                    .into()
            }
            (Kind::FromFoundation, _) => {
                "Nothing else is available, so take a card back from a foundation.".into()
            }
            (Kind::Other, _) | (_, Move::Draw) => {
                "Nothing better is available. This move changes little on its own.".into()
            }
        }
    }
}
