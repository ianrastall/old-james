//! The rules page for a solitaire ruleset, written from its settings.
//!
//! Every setting value has a hand-written sentence here, chosen by an
//! exhaustive match, so a new setting cannot be added without its text and
//! the page cannot disagree with the rules the engine plays.

use super::{Build, Empty, FaceUp, Foundations, Groups, Rules, Stock};
use crate::card::{Card, Suit};

pub struct Section {
    pub heading: &'static str,
    pub rules: Vec<(&'static str, String)>,
}

/// "one" to "twelve", then digits.
pub fn number(n: usize) -> String {
    const WORDS: [&str; 13] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        "eleven", "twelve",
    ];
    WORDS
        .get(n)
        .map_or_else(|| n.to_string(), |w| (*w).to_string())
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// "clubs", "clubs and spades", "clubs, hearts and spades".
pub fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// "column 3", "columns 2 to 7", "columns 1, 3 and 5" for zero-based indexes.
fn columns(indexes: &[usize]) -> String {
    let contiguous = indexes.windows(2).all(|w| w[1] == w[0] + 1);
    match indexes {
        [one] => format!("column {}", one + 1),
        [first, .., last] if contiguous => format!("columns {} to {}", first + 1, last + 1),
        _ => format!(
            "columns {}",
            list(
                &indexes
                    .iter()
                    .map(|i| (i + 1).to_string())
                    .collect::<Vec<_>>()
            )
        ),
    }
}

/// Groups equal values in order: [6, 6, 5, 5, 5] gives [(6, [0, 1]), (5, [2, 3, 4])].
fn runs(values: &[usize]) -> Vec<(usize, Vec<usize>)> {
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for (i, &value) in values.iter().enumerate() {
        match groups.last_mut() {
            Some((last, indexes)) if *last == value => indexes.push(i),
            _ => groups.push((value, vec![i])),
        }
    }
    groups
}

fn cards(n: usize) -> String {
    if n == 1 {
        "one card".into()
    } else {
        format!("{} cards", number(n))
    }
}

/// "a 7", "an 8", "an ace".
pub fn a(rank: u8) -> String {
    let name = Card {
        id: 0,
        suit: Suit::Clubs,
        rank,
    }
    .rank();
    if matches!(rank, 1 | 8) {
        format!("an {name}")
    } else {
        format!("a {name}")
    }
}

impl Rules {
    pub(super) fn total(&self) -> usize {
        self.suits.len() * self.copies * 13
    }

    pub(super) fn starting(&self) -> usize {
        match &self.foundations {
            Foundations::Ace {
                piles,
                start_with_aces: true,
            } => *piles,
            Foundations::Ace { .. } | Foundations::Runs { .. } => 0,
            Foundations::Clock { seeds } => seeds.len(),
        }
    }

    pub(super) fn stock_size(&self) -> usize {
        let dealt = self.deal.iter().chain(&self.extra_face_up).sum::<usize>();
        self.total() - dealt - self.starting()
    }

    pub fn sections(&self) -> Vec<Section> {
        vec![
            Section {
                heading: "Deal",
                rules: self.deal_rules(),
            },
            Section {
                heading: "Columns",
                rules: self.column_rules(),
            },
            Section {
                heading: "Stock",
                rules: self.stock_rules(),
            },
            Section {
                heading: "Foundations",
                rules: self.foundation_rules(),
            },
        ]
    }

    fn deal_rules(&self) -> Vec<(&'static str, String)> {
        let total = self.total();
        let suits: Vec<String> = self.suits.iter().map(|s| s.name().to_string()).collect();
        let deck = if self.suits.len() == 4 && self.copies == 1 {
            "Play with one 52-card pack.".to_string()
        } else if self.suits.len() == 4 {
            format!(
                "Play with {} 52-card packs shuffled together, {total} cards in all.",
                number(self.copies)
            )
        } else {
            format!(
                "Play with {total} cards: {} sets {}of {}, each from ace to king.",
                number(self.copies),
                if suits.len() > 1 { "each " } else { "" },
                list(&suits)
            )
        };
        let mut rules = vec![("deck", deck)];

        let count = self.deal.len();
        let ascending = self.deal.iter().enumerate().all(|(i, &n)| n == i + 1);
        let deal = match runs(&self.deal).as_slice() {
            [(n, _)] => format!("Deal {} to each of {} columns.", cards(*n), number(count)),
            _ if ascending => format!(
                "Deal {} columns, from one card on the left to {} on the right.",
                number(count),
                number(count)
            ),
            groups => format!(
                "Deal {} columns: {}.",
                number(count),
                list(
                    &groups
                        .iter()
                        .map(|(n, indexes)| format!(
                            "{} {} {}",
                            columns(indexes),
                            if indexes.len() == 1 { "gets" } else { "get" },
                            cards(*n)
                        ))
                        .collect::<Vec<_>>()
                )
            ),
        };
        rules.push(("deal", deal));
        rules.push((
            "face_up",
            match self.face_up {
                FaceUp::All => "All cards are dealt face up.".into(),
                FaceUp::Top => {
                    "Only the top card of each column is face up. When a face-down card is uncovered, it turns face up.".into()
                }
            },
        ));
        let extra: Vec<String> = runs(&self.extra_face_up)
            .into_iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, indexes)| {
                format!(
                    "{} more {} face up on {}",
                    number(n),
                    if n == 1 { "card" } else { "cards" },
                    if indexes.len() == 1 {
                        columns(&indexes)
                    } else {
                        format!("each of {}", columns(&indexes))
                    }
                )
            })
            .collect();
        if !extra.is_empty() {
            rules.push(("extra_face_up", format!("Then deal {}.", list(&extra))));
        }
        match &self.foundations {
            Foundations::Ace {
                piles,
                start_with_aces: true,
            } => rules.push((
                "foundation.aces_start",
                format!("The {} aces start on the foundations.", number(*piles)),
            )),
            Foundations::Clock { seeds } => {
                let starts: Vec<String> = seeds
                    .iter()
                    .enumerate()
                    .map(|(hour, seed)| {
                        format!(
                            "{} at {}",
                            Card {
                                id: 0,
                                suit: seed.suit,
                                rank: seed.rank
                            }
                            .name(),
                            hour + 1
                        )
                    })
                    .collect();
                rules.push((
                    "foundation.clock_start",
                    format!(
                        "Twelve cards start the clock piles, one for each hour: {}.",
                        list(&starts)
                    ),
                ));
            }
            _ => {}
        }
        rules
    }

    fn column_rules(&self) -> Vec<(&'static str, String)> {
        let mut rules = vec![match self.build {
            Build::Rank => ("build.rank", "Build columns down by rank, regardless of suit.".to_string()),
            Build::Alternate => (
                "build.alternate",
                "Build columns down in alternating colors: a red card goes on a black card one rank higher, and a black card on a red one.".into(),
            ),
            Build::Suit => ("build.suit", "Build columns down in suit.".into()),
            Build::SuitEitherWay => (
                "build.suit_either_way",
                "Build columns up or down in suit, one rank at a time. Aces are low, so an ace and a king do not connect.".into(),
            ),
        }];
        rules.push(match self.groups {
            Groups::Single => (
                "groups.single",
                "Move one card at a time. Only the top card of a column can move.".to_string(),
            ),
            Groups::InOrder => (
                "groups.in_order",
                "A sequence that follows the building rule can move together.".into(),
            ),
            Groups::SameSuit => (
                "groups.same_suit",
                "Only a sequence in one suit, going down by rank, can move together. A sequence of mixed suits must be moved apart one suit at a time.".into(),
            ),
            Groups::FreeCell => (
                "groups.free_cell",
                "A sequence that follows the building rule can move together if there is room to move it one card at a time: up to one more card than the empty free cells, doubled for each empty column. When the sequence moves into an empty column, that column does not count.".into(),
            ),
            Groups::Unordered => (
                "groups.unordered",
                "Any face-up card can move together with all the cards on top of it, in sequence or not.".into(),
            ),
        });
        let moves_groups = self.groups != Groups::Single;
        rules.push(match self.empty {
            Empty::Any => (
                "empty.any",
                if moves_groups {
                    "Any card or group can fill an empty column."
                } else {
                    "Any card can fill an empty column."
                }
                .to_string(),
            ),
            Empty::King => (
                "empty.king",
                if moves_groups {
                    "Only a king, or a group led by a king, can fill an empty column."
                } else {
                    "Only a king can fill an empty column."
                }
                .to_string(),
            ),
            Empty::Refill => (
                "empty.refill",
                "An empty column is filled at once from the waste, or from the stock when the waste is empty. Once both are used up, any card can fill an empty column.".into(),
            ),
        });
        if self.cells > 0 {
            rules.push((
                "cells",
                format!(
                    "{} free {} one card each. Any top card can move to an empty free cell, and a card in a free cell can move to a column or foundation.",
                    capitalized(&number(self.cells)),
                    if self.cells == 1 { "cell holds" } else { "cells hold" }
                ),
            ));
        }
        rules
    }

    fn stock_rules(&self) -> Vec<(&'static str, String)> {
        let remaining = self.stock_size();
        match self.stock {
            Stock::None => vec![(
                "stock.none",
                "Every card is dealt at the start. There is no stock.".into(),
            )],
            Stock::Waste {
                draw,
                recycle,
                max_redeals,
            } => vec![
                (
                    "stock.draw",
                    if draw == 1 {
                        format!(
                            "The other {remaining} cards form the stock. Turn one card at a time from the stock onto the waste. The top card of the waste can be played."
                        )
                    } else {
                        format!(
                            "The other {remaining} cards form the stock. Turn {} cards at a time from the stock onto the waste. Only the top card of the waste can be played.",
                            number(draw)
                        )
                    },
                ),
                (
                    "stock.redeal",
                    match (recycle, max_redeals) {
                        (false, _) => "When the stock is empty, there is no redeal.".into(),
                        (true, None) => {
                            "When the stock is empty, turn the waste over to make a new stock, as often as you like.".into()
                        }
                        (true, Some(1)) => {
                            "When the stock is empty, you can turn the waste over to make a new stock once.".into()
                        }
                        (true, Some(2)) => {
                            "When the stock is empty, you can turn the waste over to make a new stock twice.".into()
                        }
                        (true, Some(n)) => format!(
                            "When the stock is empty, you can turn the waste over to make a new stock {} times.",
                            number(n as usize)
                        ),
                    },
                ),
            ],
            Stock::Row => vec![(
                "stock.row",
                format!(
                    "The other {remaining} cards form the stock. Each deal from the stock puts one card on every column. Every column must hold at least one card first."
                ),
            )],
        }
    }

    fn foundation_rules(&self) -> Vec<(&'static str, String)> {
        let total = self.total();
        match &self.foundations {
            Foundations::Ace { piles, .. } => {
                let mut rules = vec![(
                    "foundation.ace",
                    format!(
                        "Build the {} foundations up in suit from ace to king, one card at a time. Each foundation starts with an ace.",
                        number(*piles)
                    ),
                )];
                if self.return_from_foundation {
                    rules.push((
                        "foundation.return",
                        "The top card of a foundation can be moved back to a column.".into(),
                    ));
                }
                rules.push((
                    "goal",
                    format!("You win when all {total} cards are on the foundations."),
                ));
                rules
            }
            Foundations::Runs { piles } => vec![
                (
                    "foundation.runs",
                    "When a column holds a face-up run from king down to ace in one suit, the run is removed at once. Cards are never placed on the foundations by hand.".into(),
                ),
                (
                    "goal",
                    format!("You win when all {} runs are removed.", number(*piles)),
                ),
            ],
            Foundations::Clock { .. } => vec![
                (
                    "foundation.clock",
                    "Build each clock pile up in suit, one card at a time, going from king to ace when needed, until its top card matches its hour. An ace stands for 1, a jack for 11 and a queen for 12.".into(),
                ),
                (
                    "goal",
                    format!("You win when all {total} cards are on the clock."),
                ),
            ],
        }
    }
}
