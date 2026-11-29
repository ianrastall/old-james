//! Says which rule blocks a move the person tried. Each reason names the rule
//! ID used on the rules page.

use super::text::{a, number};
use super::{
    Build, CELL, COLUMN, Empty, FOUNDATION, Foundations, Game, Groups, STOCK, Stock, WASTE,
};
use crate::card::Card;

#[derive(Debug, PartialEq)]
pub struct Explanation {
    pub rule: &'static str,
    pub text: String,
}

fn because(rule: &'static str, text: impl Into<String>) -> Option<Explanation> {
    Some(Explanation {
        rule,
        text: text.into(),
    })
}

/// "no empty columns", "one empty column", "three empty columns".
fn some(n: usize, noun: &str) -> String {
    match n {
        0 => format!("no {noun}s"),
        1 => format!("one {noun}"),
        n => format!("{} {noun}s", number(n)),
    }
}

/// Where a card sits and how many cards above it would move with it.
enum Place {
    Stock,
    Waste { top: bool },
    Column { index: usize, at: usize },
    Cell,
    Foundation { top: bool },
}

impl Game {
    fn place(&self, id: u32) -> Option<(u32, Place)> {
        if self.stock.iter().any(|c| c.id == id) {
            return Some((STOCK, Place::Stock));
        }
        if let Some(at) = self.waste.iter().position(|c| c.id == id) {
            return Some((
                WASTE,
                Place::Waste {
                    top: at + 1 == self.waste.len(),
                },
            ));
        }
        for (index, pile) in self.columns.iter().enumerate() {
            if let Some(at) = pile.cards.iter().position(|c| c.id == id) {
                return Some((COLUMN + index as u32, Place::Column { index, at }));
            }
        }
        if let Some(i) = self
            .cells
            .iter()
            .position(|c| c.is_some_and(|c| c.id == id))
        {
            return Some((CELL + i as u32, Place::Cell));
        }
        for (i, pile) in self.foundations.iter().enumerate() {
            if let Some(at) = pile.iter().position(|c| c.id == id) {
                return Some((
                    FOUNDATION + i as u32,
                    Place::Foundation {
                        top: at + 1 == pile.len(),
                    },
                ));
            }
        }
        None
    }

    /// The rule that blocks the move, or `None` when the move is legal or
    /// there is nothing to explain. `card` 0 asks about the zone's own action
    /// (drawing from the stock); `destination` 0 asks why the card cannot
    /// move anywhere.
    pub fn explain(&self, source: u32, card: u32, destination: u32) -> Option<Explanation> {
        if self.won() {
            return None;
        }
        if card == 0 {
            return if source == STOCK {
                self.explain_stock()
            } else {
                None
            };
        }
        let (from, place) = self.place(card)?;
        let card_value = self.card(card);
        let group = match place {
            Place::Stock => return None,
            Place::Waste { top: false } => {
                return because(
                    "stock.draw",
                    "Only the top card of the waste can be played.",
                );
            }
            Place::Waste { top: true } | Place::Cell => vec![card_value],
            Place::Foundation { top } => {
                if !self.rules.return_from_foundation {
                    return because("foundation.ace", "Cards on the foundations stay there.");
                }
                if !top {
                    return because(
                        "foundation.return",
                        "Only the top card of a foundation can be moved back.",
                    );
                }
                vec![card_value]
            }
            Place::Column { index, at } => {
                let pile = &self.columns[index];
                if at < pile.first_up {
                    return because(
                        "face_up",
                        "Face-down cards cannot be moved. A face-down card turns face up when the cards on it are moved away.",
                    );
                }
                let cards = &pile.cards[at..];
                if let Some(reason) = self.explain_group(cards) {
                    return Some(reason);
                }
                cards.to_vec()
            }
        };
        if destination == 0 {
            if self.choices().iter().any(|c| c.view.card == card) {
                return None;
            }
            return because(
                "moves",
                format!(
                    "There is no legal move for the {} right now.",
                    card_value.name()
                ),
            );
        }
        if destination == from {
            return None;
        }
        self.explain_destination(from, &group, destination)
    }

    fn card(&self, id: u32) -> Card {
        self.stock
            .iter()
            .chain(&self.waste)
            .chain(self.columns.iter().flat_map(|p| &p.cards))
            .chain(self.cells.iter().flatten())
            .chain(self.foundations.iter().flatten())
            .copied()
            .find(|c| c.id == id)
            .expect("the card was placed")
    }

    fn explain_stock(&self) -> Option<Explanation> {
        if self.choices().iter().any(|c| c.view.source == STOCK) {
            return None;
        }
        match self.rules.stock {
            Stock::None => None,
            Stock::Waste { recycle: false, .. } => because(
                "stock.redeal",
                "The stock is empty, and this game has no redeal.",
            ),
            Stock::Waste { .. } if self.waste.is_empty() => {
                because("stock.redeal", "The stock and the waste are both empty.")
            }
            Stock::Waste { .. } => because(
                "stock.redeal",
                "The stock is empty, and no redeals are left.",
            ),
            Stock::Row if self.stock.is_empty() => because("stock.row", "The stock is empty."),
            Stock::Row => {
                let empty = self
                    .columns
                    .iter()
                    .position(|p| p.cards.is_empty())
                    .map_or(0, |i| i + 1);
                because(
                    "stock.row",
                    format!(
                        "Every column needs at least one card before the stock can deal a row. Column {empty} is empty."
                    ),
                )
            }
        }
    }

    /// Why the cards on top of the first one cannot move with it.
    fn explain_group(&self, cards: &[Card]) -> Option<Explanation> {
        let break_at = cards
            .windows(2)
            .position(|w| !self.group_link(w[0], w[1]))?;
        let (lower, upper) = (cards[break_at], cards[break_at + 1]);
        let card = cards[0].name();
        match self.rules.groups {
            Groups::Unordered => None,
            Groups::Single => because(
                "groups.single",
                format!(
                    "Cards move one at a time, so the {card} must wait until the cards on it are moved."
                ),
            ),
            Groups::SameSuit if upper.rank + 1 == lower.rank => because(
                "groups.same_suit",
                format!(
                    "The {} and the {} are different suits. Only a sequence in one suit can move together.",
                    upper.name(),
                    lower.name()
                ),
            ),
            Groups::SameSuit => because(
                "groups.same_suit",
                format!(
                    "The {} is not one rank below the {}, so the {card} cannot move with the cards on it.",
                    upper.name(),
                    lower.name()
                ),
            ),
            Groups::InOrder | Groups::FreeCell => because(
                if self.rules.groups == Groups::InOrder {
                    "groups.in_order"
                } else {
                    "groups.free_cell"
                },
                format!(
                    "The {} does not build on the {}, so the {card} cannot move with the cards on it.",
                    upper.name(),
                    lower.name()
                ),
            ),
        }
    }

    /// What can be built on `top` in a column, or `None` when nothing can.
    fn wanted_on(&self, top: Card) -> Option<String> {
        let suit = top.suit.name();
        match self.rules.build {
            _ if top.rank == 1 && self.rules.build != Build::SuitEitherWay => None,
            Build::Rank => Some(a(top.rank - 1)),
            Build::Alternate => Some(format!(
                "a {} {}",
                if top.suit.red() { "black" } else { "red" },
                Card {
                    rank: top.rank - 1,
                    ..top
                }
                .rank()
            )),
            Build::Suit => Some(format!("{} of {suit}", a(top.rank - 1))),
            Build::SuitEitherWay => Some(match top.rank {
                1 => format!("{} of {suit}", a(2)),
                13 => format!("{} of {suit}", a(12)),
                rank => format!(
                    "{} or {} of {suit}",
                    a(rank - 1),
                    Card {
                        rank: rank + 1,
                        ..top
                    }
                    .rank()
                ),
            }),
        }
    }

    fn explain_destination(&self, from: u32, group: &[Card], to: u32) -> Option<Explanation> {
        let card = group[0];
        let name = card.name();
        if to == STOCK || to == WASTE {
            return because(
                "stock.draw",
                "Cards cannot be placed on the stock or the waste.",
            );
        }
        if to >= COLUMN {
            let index = (to - COLUMN) as usize;
            let pile = self.columns.get(index)?;
            let build_rule = match self.rules.build {
                Build::Rank => "build.rank",
                Build::Alternate => "build.alternate",
                Build::Suit => "build.suit",
                Build::SuitEitherWay => "build.suit_either_way",
            };
            match pile.cards.last() {
                None if self.rules.empty == Empty::King && card.rank != 13 => {
                    return because(
                        "empty.king",
                        format!("Only a king can fill an empty column, not the {name}."),
                    );
                }
                Some(&top) if !self.builds_on(card, top) => {
                    return because(
                        build_rule,
                        match self.wanted_on(top) {
                            Some(wanted) => format!(
                                "The {name} cannot go on the {}. Only {wanted} can.",
                                top.name()
                            ),
                            None => format!("Nothing can be built on the {}.", top.name()),
                        },
                    );
                }
                _ => {}
            }
            if self.rules.groups == Groups::FreeCell && group.len() > 1 {
                let empty_columns = self.columns.iter().filter(|p| p.cards.is_empty()).count()
                    - usize::from(pile.cards.is_empty());
                let empty_cells = self.cells.iter().filter(|c| c.is_none()).count();
                let room = (empty_cells + 1) * (1 << empty_columns);
                if group.len() > room {
                    return because(
                        "groups.free_cell",
                        format!(
                            "With {} and {} to spare, {} can move together, and this sequence has {}.",
                            some(empty_cells, "empty free cell"),
                            some(empty_columns, "empty column"),
                            if room == 1 {
                                "only one card".to_string()
                            } else {
                                format!("only {} cards", number(room))
                            },
                            number(group.len())
                        ),
                    );
                }
            }
            return None;
        }
        if to >= CELL {
            let cell = self.cells.get((to - CELL) as usize)?;
            if group.len() > 1 {
                return because(
                    "cells",
                    format!(
                        "A free cell holds one card, so the {name} cannot go there with the cards on it."
                    ),
                );
            }
            if (CELL..COLUMN).contains(&from) {
                return because(
                    "cells",
                    "A card in a free cell moves to a column or foundation, not to another free cell.",
                );
            }
            if cell.is_some() {
                return because("cells", "That free cell already holds a card.");
            }
            return None;
        }
        if to >= FOUNDATION {
            let index = (to - FOUNDATION) as usize;
            let pile = self.foundations.get(index)?;
            let rule = match self.rules.foundations {
                Foundations::Ace { .. } => "foundation.ace",
                Foundations::Runs { .. } => "foundation.runs",
                Foundations::Clock { .. } => "foundation.clock",
            };
            if let Foundations::Runs { .. } = self.rules.foundations {
                return because(
                    rule,
                    "Cards are not placed here by hand. A complete run from king to ace in one suit is removed by itself.",
                );
            }
            if group.len() > 1 {
                return because(
                    rule,
                    format!(
                        "Cards go to the foundations one at a time. Move the cards on the {name} first."
                    ),
                );
            }
            if (FOUNDATION..CELL).contains(&from) {
                return because(rule, "Cards cannot move from one foundation to another.");
            }
            match (&self.rules.foundations, pile.last()) {
                (Foundations::Ace { .. }, None) if card.rank != 1 => {
                    return because(rule, "A foundation starts with an ace.");
                }
                (Foundations::Ace { .. }, Some(top)) if top.rank == 13 => {
                    return because(rule, "That foundation is complete.");
                }
                (Foundations::Ace { .. }, Some(top))
                    if top.suit != card.suit || top.rank + 1 != card.rank =>
                {
                    return because(
                        rule,
                        format!(
                            "That foundation needs the {} next.",
                            Card {
                                rank: top.rank + 1,
                                ..*top
                            }
                            .name()
                        ),
                    );
                }
                (Foundations::Clock { seeds }, Some(top)) => {
                    if top.rank == seeds[index].stop {
                        return because(rule, "That clock pile is complete.");
                    }
                    let next = Card {
                        rank: top.rank % 13 + 1,
                        ..*top
                    };
                    if next.suit != card.suit || next.rank != card.rank {
                        return because(
                            rule,
                            format!("That clock pile needs the {} next.", next.name()),
                        );
                    }
                }
                _ => {}
            }
            return None;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::Suit;
    use crate::solitaire::{Pile, Rules};

    fn rules(json: &str) -> Rules {
        let crate::Rules::Solitaire(rules) = crate::Ruleset::read(json).unwrap().rules else {
            panic!("expected solitaire rules");
        };
        rules
    }

    fn solitaire_files() -> Vec<(String, Rules)> {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../rulesets");
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        files.sort();
        files
            .into_iter()
            .filter_map(|path| {
                let json = std::fs::read_to_string(&path).unwrap();
                match crate::Ruleset::read(&json).unwrap().rules {
                    crate::Rules::Solitaire(rules) => {
                        Some((path.file_name().unwrap().to_string_lossy().into(), rules))
                    }
                    _ => None,
                }
            })
            .collect()
    }

    // Test cards use IDs outside the dealt deck, which stays in the stock.
    fn card(suit: Suit, rank: u8, id: u32) -> Card {
        Card {
            id: 1000 + id,
            suit,
            rank,
        }
    }

    fn zones(game: &Game) -> Vec<u32> {
        let mut zones = vec![STOCK, WASTE];
        zones.extend((0..game.cells.len() as u32).map(|i| CELL + i));
        zones.extend((0..game.foundations.len() as u32).map(|i| FOUNDATION + i));
        zones.extend((0..game.columns.len() as u32).map(|i| COLUMN + i));
        zones
    }

    /// Every card on the table outside the stock, with the zone it is in.
    fn placed(game: &Game) -> Vec<(u32, Card)> {
        let mut cards: Vec<(u32, Card)> = game.waste.iter().map(|c| (WASTE, *c)).collect();
        for (i, pile) in game.columns.iter().enumerate() {
            cards.extend(pile.cards.iter().map(|c| (COLUMN + i as u32, *c)));
        }
        for (i, cell) in game.cells.iter().enumerate() {
            cards.extend(cell.iter().map(|c| (CELL + i as u32, *c)));
        }
        for (i, pile) in game.foundations.iter().enumerate() {
            cards.extend(pile.iter().map(|c| (FOUNDATION + i as u32, *c)));
        }
        cards
    }

    #[test]
    fn every_illegal_move_is_explained_and_no_legal_one_is() {
        let mut checked = 0;
        for (file, rules) in solitaire_files() {
            for seed in 0..6 {
                let mut game = Game::new(rules.clone(), seed);
                let mut state = seed.wrapping_mul(6_364_136_223_846_793_005) | 1;
                for _ in 0..60 {
                    let choices = game.choices();
                    if game.won() {
                        break;
                    }
                    let has_stock_action = choices.iter().any(|c| c.view.source == STOCK);
                    if rules.stock != Stock::None {
                        assert_eq!(
                            game.explain(STOCK, 0, 0).is_none(),
                            has_stock_action,
                            "{file} seed {seed}: stock"
                        );
                    }
                    for (from, card) in placed(&game) {
                        let movable = choices.iter().any(|c| c.view.card == card.id);
                        assert_eq!(
                            game.explain(from, card.id, 0).is_none(),
                            movable,
                            "{file} seed {seed}: {} anywhere",
                            card.name()
                        );
                        for to in zones(&game) {
                            if to == from {
                                continue;
                            }
                            let legal = choices
                                .iter()
                                .any(|c| c.view.card == card.id && c.view.destination == to);
                            let reason = game.explain(from, card.id, to);
                            assert_eq!(
                                reason.is_none(),
                                legal,
                                "{file} seed {seed}: {} to zone {to}: {reason:?}",
                                card.name()
                            );
                            checked += 1;
                        }
                    }
                    if choices.is_empty() {
                        break;
                    }
                    state = state
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    let pick = (state >> 33) as usize % choices.len();
                    game.apply(choices.into_iter().nth(pick).unwrap().op);
                }
            }
        }
        assert!(checked > 100_000, "checked {checked} moves");
    }

    #[test]
    fn spider_explains_why_a_mixed_suit_sequence_stays_put() {
        let mut game = Game::new(
            rules(include_str!("../../../rulesets/spider-two-suits.json")),
            1,
        );
        let eight = card(Suit::Hearts, 8, 1);
        let seven = card(Suit::Spades, 7, 2);
        let nine = card(Suit::Spades, 9, 3);
        game.columns = vec![
            Pile {
                cards: vec![eight, seven],
                first_up: 0,
            },
            Pile {
                cards: vec![nine],
                first_up: 0,
            },
        ];
        // Building across suits is allowed, but the two cards cannot then move as one.
        assert!(game.builds_on(seven, eight));
        let reason = game.explain(COLUMN, eight.id, COLUMN + 1).unwrap();
        assert_eq!(reason.rule, "groups.same_suit");
        assert_eq!(
            reason.text,
            "The 7 of spades and the 8 of hearts are different suits. Only a sequence in one suit can move together."
        );
    }

    #[test]
    fn klondike_names_the_card_a_column_needs() {
        let mut game = Game::new(rules(include_str!("../../../rulesets/klondike.json")), 1);
        let seven = card(Suit::Clubs, 7, 1);
        let eight = card(Suit::Clubs, 8, 2);
        let queen = card(Suit::Hearts, 12, 3);
        game.columns = vec![
            Pile {
                cards: vec![seven],
                first_up: 0,
            },
            Pile {
                cards: vec![eight],
                first_up: 0,
            },
            Pile {
                cards: vec![],
                first_up: 0,
            },
            Pile {
                cards: vec![queen],
                first_up: 0,
            },
        ];
        let reason = game.explain(COLUMN, seven.id, COLUMN + 1).unwrap();
        assert_eq!(reason.rule, "build.alternate");
        assert_eq!(
            reason.text,
            "The 7 of clubs cannot go on the 8 of clubs. Only a red 7 can."
        );
        let reason = game.explain(COLUMN, seven.id, COLUMN + 2).unwrap();
        assert_eq!(reason.rule, "empty.king");
        let reason = game.explain(COLUMN, seven.id, FOUNDATION).unwrap();
        assert_eq!(reason.text, "A foundation starts with an ace.");
    }

    #[test]
    fn freecell_counts_the_room_to_move_a_sequence() {
        let mut game = Game::new(rules(include_str!("../../../rulesets/freecell.json")), 1);
        let run = [
            card(Suit::Spades, 9, 1),
            card(Suit::Hearts, 8, 2),
            card(Suit::Clubs, 7, 3),
        ];
        let ten = card(Suit::Diamonds, 10, 4);
        let filler = card(Suit::Clubs, 1, 5);
        game.columns = vec![
            Pile {
                cards: run.to_vec(),
                first_up: 0,
            },
            Pile {
                cards: vec![ten],
                first_up: 0,
            },
        ];
        game.cells = vec![Some(filler), Some(filler), Some(filler), None];
        let reason = game.explain(COLUMN, run[0].id, COLUMN + 1).unwrap();
        assert_eq!(reason.rule, "groups.free_cell");
        assert_eq!(
            reason.text,
            "With one empty free cell and no empty columns to spare, only two cards can move together, and this sequence has three."
        );
    }

    #[test]
    fn every_solitaire_rules_page_is_written_from_settings() {
        for (file, rules) in solitaire_files() {
            let sections = rules.sections();
            assert!(sections.iter().all(|s| !s.rules.is_empty()), "{file}");
            for (id, text) in sections.iter().flat_map(|s| &s.rules) {
                assert!(
                    !id.is_empty() && text.ends_with('.'),
                    "{file}: {id}: {text}"
                );
                assert!(!text.contains('{'), "{file}: {text}");
            }
            if std::env::var_os("PRINT_RULES").is_some() {
                println!("== {file}");
                for section in sections {
                    println!("  {}", section.heading);
                    for (id, text) in section.rules {
                        println!("    [{id}] {text}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_bad_setting_is_named() {
        let klondike = include_str!("../../../rulesets/klondike.json");
        let error = crate::Ruleset::read(&klondike.replace("\"copies\": 1", "\"copies\": 9"));
        assert_eq!(error.unwrap_err(), "\"copies\" must be from 1 to 8.");
        let error = crate::Ruleset::read(&klondike.replace("\"draw\": 1", "\"draw\": 4"));
        assert_eq!(error.unwrap_err(), "\"draw\" must be from 1 to 3.");
    }
}
