//! The rules page for Pyramid and TriPeaks, and the reasons a move is
//! refused. The layout, stock and redeal counts come from the engine, so the
//! page cannot disagree with the game.

use super::{FIRST_CELL, Game, Mode, PEAKS, PYRAMID, REDEALS, Rules, STOCK, WASTE};
use crate::card::Card;
use crate::words::{list, number, rank};
use crate::{Explanation, Section, because};

impl Mode {
    fn layout(self) -> &'static [&'static [u32]] {
        match self {
            Self::Pyramid => PYRAMID,
            Self::Tripeaks => PEAKS,
        }
    }

    fn uncovered_rule(self) -> &'static str {
        match self {
            Self::Pyramid => "pyramid.uncovered",
            Self::Tripeaks => "tripeaks.uncovered",
        }
    }
}

impl Rules {
    pub fn sections(&self) -> Vec<Section> {
        let rows = self.mode.layout();
        let dealt: usize = rows.iter().map(|row| row.len()).sum();
        let starter = usize::from(self.mode == Mode::Tripeaks);
        let stock = 52 - dealt - starter;
        let deal = match self.mode {
            Mode::Pyramid => vec![
                ("deck", "Play with one 52-card pack.".to_string()),
                (
                    "layout",
                    format!(
                        "Deal {dealt} cards face up in a pyramid of {} rows, from one card at the top to {} at the bottom. Each card is covered by the two cards that overlap it in the row below.",
                        number(rows.len()),
                        number(rows[rows.len() - 1].len())
                    ),
                ),
                ("stock", format!("The other {stock} cards form the stock.")),
            ],
            Mode::Tripeaks => vec![
                ("deck", "Play with one 52-card pack.".to_string()),
                (
                    "layout",
                    format!(
                        "Deal {dealt} cards in three overlapping peaks, in {} rows of {} cards. Only the bottom row is dealt face up. Each card is covered by the two cards that overlap it in the row below.",
                        number(rows.len()),
                        list(&rows.iter().map(|row| number(row.len())).collect::<Vec<_>>())
                    ),
                ),
                (
                    "stock",
                    format!("One card starts the waste. The other {stock} cards form the stock."),
                ),
            ],
        };
        let play = match self.mode {
            Mode::Pyramid => vec![
                (
                    "pyramid.uncovered",
                    "A card can be played once both cards covering it are removed.".to_string(),
                ),
                (
                    "pyramid.pairs",
                    "Remove two uncovered cards whose ranks add up to 13. An ace counts as 1, a jack as 11 and a queen as 12. The top card of the waste can be one of the pair.".into(),
                ),
                (
                    "pyramid.kings",
                    "A king counts as 13 and is removed on its own, from the pyramid or the waste.".into(),
                ),
            ],
            Mode::Tripeaks => vec![
                (
                    "tripeaks.uncovered",
                    "A card turns face up and can be played once both cards covering it are removed.".to_string(),
                ),
                (
                    "tripeaks.play",
                    "Move an uncovered card onto the waste if it is one rank above or below the top waste card, in any suit. Kings and aces are next to each other, so an ace can go on a king and a king on an ace.".into(),
                ),
            ],
        };
        let redeal = match REDEALS[self.mode as usize] {
            0 => "When the stock is empty, there is no redeal.".to_string(),
            1 => "When the stock is empty, you can turn the waste over to make a new stock once."
                .into(),
            2 => "When the stock is empty, you can turn the waste over to make a new stock twice."
                .into(),
            n => format!(
                "When the stock is empty, you can turn the waste over to make a new stock {} times.",
                number(n.into())
            ),
        };
        let draw = match self.mode {
            Mode::Pyramid => "Turn one card at a time from the stock onto the waste.",
            Mode::Tripeaks => {
                "Turn one card at a time from the stock onto the waste to change the card you play on."
            }
        };
        vec![
            Section {
                heading: "Deal",
                rules: deal,
            },
            Section {
                heading: "Play",
                rules: play,
            },
            Section {
                heading: "Stock",
                rules: vec![("stock.draw", draw.into()), ("stock.redeal", redeal)],
            },
            Section {
                heading: "Goal",
                rules: vec![(
                    "goal",
                    format!(
                        "You win when all {dealt} cards in the {} are cleared. Cards left in the stock and waste do not count.",
                        match self.mode {
                            Mode::Pyramid => "pyramid",
                            Mode::Tripeaks => "peaks",
                        }
                    ),
                )],
            },
        ]
    }
}

impl Game {
    fn covering(&self, index: usize) -> Vec<Card> {
        let cell = &self.cells[index];
        self.cells
            .iter()
            .filter(|lower| {
                lower.layer == cell.layer + 1 && lower.column.abs_diff(cell.column) == 1
            })
            .filter_map(|lower| lower.card)
            .collect()
    }

    /// The card in a zone the person can see and use: a tableau card or the
    /// top of the waste.
    fn card_in(&self, zone: u32) -> Option<Card> {
        if zone == WASTE {
            self.waste.last().copied()
        } else if zone >= FIRST_CELL {
            self.cells.get((zone - FIRST_CELL) as usize)?.card
        } else {
            None
        }
    }

    fn covered(&self, zone: u32, card: Card) -> Option<Explanation> {
        if zone < FIRST_CELL {
            return None;
        }
        let index = (zone - FIRST_CELL) as usize;
        if self.exposed(&self.cells[index]) {
            return None;
        }
        let covers: Vec<String> = self
            .covering(index)
            .iter()
            .map(|c| format!("the {}", c.name()))
            .collect();
        let them = if covers.len() == 1 { "it" } else { "them" };
        because(
            self.mode.uncovered_rule(),
            match self.mode {
                Mode::Pyramid => format!(
                    "The {} is covered by {}. Remove {them} first.",
                    card.name(),
                    list(&covers)
                ),
                Mode::Tripeaks => format!(
                    "This card is face down. It turns face up when {} {} removed.",
                    list(&covers),
                    if covers.len() == 1 { "is" } else { "are" }
                ),
            },
        )
    }

    /// The rule that blocks the move, or `None` when the move is legal or
    /// there is nothing to explain. `card` 0 asks about the source zone
    /// itself; `destination` 0 asks why the card cannot be played at all.
    pub fn explain(&self, source: u32, card: u32, destination: u32) -> Option<Explanation> {
        if self.remaining() == 0 {
            return None;
        }
        let choices = self.choices();
        let from = if card == 0 {
            source
        } else if self.waste.last().is_some_and(|c| c.id == card) {
            WASTE
        } else {
            FIRST_CELL
                + self
                    .cells
                    .iter()
                    .position(|cell| cell.card.is_some_and(|c| c.id == card))?
                    as u32
        };
        if from == STOCK {
            if choices.iter().any(|c| c.view.source == STOCK) {
                return None;
            }
            return if self.stock.is_empty()
                && self.redeals_left == 0
                && REDEALS[self.mode as usize] > 0
            {
                because(
                    "stock.redeal",
                    "The stock is empty, and no redeals are left.",
                )
            } else if self.waste.is_empty() {
                because("stock.redeal", "The stock and the waste are both empty.")
            } else {
                because(
                    "stock.redeal",
                    "The stock is empty, and this game has no redeal.",
                )
            };
        }
        let legal = choices.iter().any(|c| {
            c.view.source == from && (destination == 0 || c.view.destination == destination)
        });
        if legal || (destination != 0 && destination == from) {
            return None;
        }
        let card = self.card_in(from)?;
        // This also covers a face-down TriPeaks card, which is asked about by its place.
        if let Some(reason) = self.covered(from, card) {
            return Some(reason);
        }
        match self.mode {
            Mode::Tripeaks => {
                if from == WASTE {
                    return because(
                        "tripeaks.play",
                        "The waste card stays where it is. Play an uncovered card from the peaks onto it.",
                    );
                }
                let top = self.waste.last()?;
                because(
                    "tripeaks.play",
                    format!(
                        "The {} is not one rank above or below the {} on the waste.",
                        card.name(),
                        top.name()
                    ),
                )
            }
            Mode::Pyramid if destination == 0 => {
                let need = 13 - card.rank;
                because(
                    "pyramid.pairs",
                    format!(
                        "The {} needs an uncovered {} to make 13, and none is available right now.",
                        card.name(),
                        rank(need)
                    ),
                )
            }
            Mode::Pyramid => {
                if card.rank == 13 {
                    return because(
                        "pyramid.kings",
                        format!("The {} is removed on its own, not in a pair.", card.name()),
                    );
                }
                if destination == STOCK {
                    return because(
                        "pyramid.pairs",
                        "Cards are paired with each other, not placed on the stock.",
                    );
                }
                let other = self.card_in(destination)?;
                if let Some(reason) = self.covered(destination, other) {
                    return Some(reason);
                }
                if other.rank == 13 {
                    return because(
                        "pyramid.kings",
                        format!("The {} is removed on its own, not in a pair.", other.name()),
                    );
                }
                because(
                    "pyramid.pairs",
                    format!(
                        "The {} and the {} add up to {}, not 13.",
                        card.name(),
                        other.name(),
                        card.rank + other.rank
                    ),
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::Suit;

    fn game(mode: Mode, seed: u64) -> Game {
        Game::new(Rules { mode }, seed)
    }

    fn zones(game: &Game) -> Vec<u32> {
        let mut zones = vec![STOCK, WASTE];
        zones.extend((0..game.cells.len() as u32).map(|i| FIRST_CELL + i));
        zones
    }

    #[test]
    fn every_refused_move_is_explained_and_no_legal_one_is() {
        let mut checked = 0;
        for mode in [Mode::Pyramid, Mode::Tripeaks] {
            for seed in 0..20 {
                let mut game = game(mode, seed);
                let mut state = seed.wrapping_mul(6_364_136_223_846_793_005) | 1;
                for _ in 0..80 {
                    let choices = game.choices();
                    if game.remaining() == 0 {
                        break;
                    }
                    assert_eq!(
                        game.explain(STOCK, 0, 0).is_none(),
                        choices.iter().any(|c| c.view.source == STOCK),
                        "{mode:?} seed {seed}: stock"
                    );
                    for from in zones(&game).into_iter().skip(1) {
                        let Some(card) = game.card_in(from) else {
                            continue;
                        };
                        let hidden = mode == Mode::Tripeaks
                            && from >= FIRST_CELL
                            && !game.exposed(&game.cells[(from - FIRST_CELL) as usize]);
                        // The app sends a face-down card by its place only.
                        let id = if hidden { 0 } else { card.id };
                        let playable = choices.iter().any(|c| c.view.source == from);
                        assert_eq!(
                            game.explain(from, id, 0).is_none(),
                            playable,
                            "{mode:?} seed {seed}: {}",
                            card.name()
                        );
                        if mode == Mode::Tripeaks || hidden {
                            continue;
                        }
                        for to in zones(&game) {
                            if to == from || (to != STOCK && game.card_in(to).is_none()) {
                                continue;
                            }
                            let legal = choices
                                .iter()
                                .any(|c| c.view.source == from && c.view.destination == to);
                            let reason = game.explain(from, card.id, to);
                            assert_eq!(
                                reason.is_none(),
                                legal,
                                "{mode:?} seed {seed}: {} with zone {to}: {reason:?}",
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
        assert!(checked > 10_000, "checked {checked} pairs");
    }

    fn card(rank: u8, suit: Suit) -> Card {
        Card {
            rank,
            suit,
            id: 1000 + u32::from(rank) + 13 * suit as u32,
        }
    }

    #[test]
    fn pyramid_names_the_covering_cards_and_the_sum() {
        let mut game = game(Mode::Pyramid, 0);
        for cell in &mut game.cells {
            cell.card = None;
        }
        let five = card(5, Suit::Hearts);
        let nine = card(9, Suit::Clubs);
        let two = card(2, Suit::Spades);
        game.cells[15].card = Some(five);
        game.cells[21].card = Some(nine);
        game.cells[22].card = Some(two);
        let reason = game.explain(FIRST_CELL + 15, five.id, 0).unwrap();
        assert_eq!(reason.rule, "pyramid.uncovered");
        assert_eq!(
            reason.text,
            "The 5 of hearts is covered by the 9 of clubs and the 2 of spades. Remove them first."
        );
        let reason = game
            .explain(FIRST_CELL + 21, nine.id, FIRST_CELL + 22)
            .unwrap();
        assert_eq!(
            reason.text,
            "The 9 of clubs and the 2 of spades add up to 11, not 13."
        );
    }

    #[test]
    fn tripeaks_says_which_rank_it_needs() {
        let mut game = game(Mode::Tripeaks, 0);
        let five = card(5, Suit::Hearts);
        game.cells[27].card = Some(five);
        game.waste = vec![card(9, Suit::Clubs)];
        let reason = game.explain(FIRST_CELL + 27, five.id, 0).unwrap();
        assert_eq!(reason.rule, "tripeaks.play");
        assert_eq!(
            reason.text,
            "The 5 of hearts is not one rank above or below the 9 of clubs on the waste."
        );
        let reason = game.explain(FIRST_CELL, 0, 0).unwrap();
        assert_eq!(reason.rule, "tripeaks.uncovered");
        assert!(reason.text.starts_with("This card is face down."));
    }

    #[test]
    fn rules_pages_print() {
        for mode in [Mode::Pyramid, Mode::Tripeaks] {
            for section in (Rules { mode }).sections() {
                assert!(!section.rules.is_empty());
                for (id, text) in section.rules {
                    assert!(text.ends_with('.'), "{id}");
                    if std::env::var_os("PRINT_RULES").is_some() {
                        println!("[{id}] {text}");
                    }
                }
            }
        }
    }
}
