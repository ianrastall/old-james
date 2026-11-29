//! Rules pages for Gin Rummy and Basic Rummy, and the reasons a card cannot
//! be discarded or laid off. The person is seat 0.

use super::{DISCARD, Game, MELD, Mode, NAMES, Phase, Rules, cards_text, fits};
use crate::card::Card;
use crate::{Explanation, Section, because};

impl Rules {
    pub fn sections(&self) -> Vec<Section> {
        let target = self.target;
        let deal = (
            "deal",
            "Two players each get ten cards from one 52-card pack. The next card starts the discard pile and the rest form the stock. The winner of a deal deals the next one; after a deal with no score, the deal passes to the other player.".to_string(),
        );
        let values = "Aces count 1, face cards 10 and other cards their number.";
        let goal = (
            "goal",
            format!("The first player to reach {target} points wins."),
        );
        match self.mode {
            Mode::Gin => vec![
                Section {
                    heading: "Deal",
                    rules: vec![deal],
                },
                Section {
                    heading: "Play",
                    rules: vec![
                        ("upcard", "The non-dealer, then the dealer, may take the first upcard. If both pass, the non-dealer draws the first card from the stock.".into()),
                        ("turn", "On each turn, draw the top card of the stock or take the top discard, then discard.".into()),
                        ("taken", "A card taken from the discard pile cannot be discarded on the same turn.".into()),
                        ("melds", format!("Sets are three or four cards of one rank. Runs are three or more cards in sequence in one suit, with the ace low. Cards in no set or run are deadwood. {values}")),
                        ("knock", format!("You may knock instead of an ordinary discard when your deadwood after discarding is {} or less. Knocking with no deadwood is gin. Both hands are arranged for the least deadwood.", self.knock_limit)),
                        ("layoff", "After a knock, the other player's deadwood that fits the knocker's sets and runs is laid off on them and no longer counts. Nothing can be laid off on gin.".into()),
                        ("stock.end", "If a discard leaves two cards or fewer in the stock, the deal ends with no score.".into()),
                    ],
                },
                Section {
                    heading: "Scoring",
                    rules: vec![
                        ("score.knock", "When the knocker has less deadwood, the knocker scores the difference.".into()),
                        ("score.gin", format!("Gin scores {} plus the other player's deadwood.", self.gin_bonus)),
                        ("score.undercut", format!("When the other player's deadwood is equal to or less than the knocker's, they undercut and score {} plus the difference.", self.undercut)),
                        goal,
                    ],
                },
            ],
            Mode::Basic => vec![
                Section {
                    heading: "Deal",
                    rules: vec![deal],
                },
                Section {
                    heading: "Play",
                    rules: vec![
                        ("turn", "The non-dealer plays first. On each turn, draw the top card of the stock or take the top discard, then meld or lay off if you like, then discard one card.".into()),
                        ("melds", "A meld is three or four cards of one rank, or three or more cards in sequence in one suit, with the ace low.".into()),
                        ("layoff", "You may lay off cards that extend any meld on the table, yours or your opponent's.".into()),
                        ("taken", "A card taken from the discard pile cannot be discarded on the same turn, and you cannot meld or lay off in a way that leaves it as your only card unless it can be played too.".into()),
                        ("stock.end", "When the stock runs out, the discard pile is turned over once to make a new stock. If it runs out again, the deal ends with no score.".into()),
                        ("out", "You go out when you have no cards left, by melding, laying off or discarding your last card.".into()),
                    ],
                },
                Section {
                    heading: "Scoring",
                    rules: vec![
                        ("score", format!("The player who goes out scores the value of the cards left in the other hand. {values}")),
                        ("rummy", "Going out without having melded or laid off on an earlier turn scores double.".into()),
                        goal,
                    ],
                },
            ],
        }
    }
}

impl Game {
    /// Why the person cannot use this card now, or `None` when they can or
    /// there is nothing to explain. `destination` is the discard pile, a
    /// meld on the table, or 0 for anywhere.
    pub fn explain(&self, source: u32, card: u32, destination: u32) -> Option<Explanation> {
        if card == 0 || matches!(self.phase, Phase::Between | Phase::Finished) {
            return None;
        }
        if self.actor() != 0 {
            return because("turn", format!("It is {}'s turn.", NAMES[self.actor()]));
        }
        if source == DISCARD && self.discard.last().is_some_and(|c| c.id == card) {
            return match self.phase {
                Phase::Draw if self.must_draw => because(
                    "upcard",
                    "After both players pass on the upcard, the first draw comes from the stock.",
                ),
                Phase::Play => because(
                    "turn",
                    "You have already drawn this turn. Discard a card to end it.",
                ),
                _ => None,
            };
        }
        let card = *self.hands[0].iter().find(|c| c.id == card)?;
        match self.phase {
            Phase::Offer => because("upcard", "Take the upcard or pass first."),
            Phase::Draw => because("turn", "Draw from the stock or take the top discard first."),
            Phase::Play => self.why_not(card, destination),
            _ => None,
        }
    }

    /// Why the seat to play cannot move `card` to `destination` (0 for
    /// anywhere), or `None` when it can.
    pub(super) fn why_not(&self, card: Card, destination: u32) -> Option<Explanation> {
        let legal = self.choices().iter().any(|c| {
            c.view.card == card.id && (destination == 0 || c.view.destination == destination)
        });
        if legal {
            return None;
        }
        let taken = self.hands[self.turn]
            .iter()
            .find(|c| Some(c.id) == self.taken)
            .copied();
        if destination >= MELD {
            let (_, group) = self.groups.get((destination - MELD) as usize)?;
            if !fits(card, group) {
                return because(
                    "layoff",
                    format!("The {} does not extend {}.", card.name(), cards_text(group)),
                );
            }
            if let Some(taken) = taken {
                return because(
                    "taken",
                    format!(
                        "That would leave only the {}, which you took from the discard pile and cannot discard this turn.",
                        taken.name()
                    ),
                );
            }
            return None;
        }
        if Some(card.id) == self.taken {
            return because(
                "taken",
                format!(
                    "You took the {} from the discard pile, so you cannot discard it this turn.",
                    card.name()
                ),
            );
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_refused_card_is_explained_and_no_legal_one_is() {
        let mut checked = 0;
        for mode in [Mode::Gin, Mode::Basic] {
            for seed in 0..15 {
                let rules = Rules {
                    mode,
                    target: 100,
                    knock_limit: if mode == Mode::Gin { 10 } else { 0 },
                    gin_bonus: if mode == Mode::Gin { 25 } else { 0 },
                    undercut: if mode == Mode::Gin { 25 } else { 0 },
                };
                let mut game = Game::new(rules, seed);
                let mut state = seed.wrapping_mul(6_364_136_223_846_793_005) | 1;
                for _ in 0..400 {
                    if game.phase == Phase::Finished {
                        break;
                    }
                    let choices = game.choices();
                    if game.phase == Phase::Play {
                        let mut places = vec![0, DISCARD];
                        places.extend((0..game.groups.len() as u32).map(|i| MELD + i));
                        for card in game.hands[game.turn].clone() {
                            for &to in &places {
                                let legal = choices.iter().any(|c| {
                                    c.view.card == card.id && (to == 0 || c.view.destination == to)
                                });
                                let reason = game.why_not(card, to);
                                assert_eq!(
                                    reason.is_none(),
                                    legal,
                                    "{mode:?} seed {seed}: {} to {to}: {reason:?}",
                                    card.name()
                                );
                                checked += 1;
                            }
                        }
                    }
                    state = state
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(1_442_695_040_888_963_407);
                    let pick = (state >> 33) as usize % choices.len();
                    game.apply(choices.into_iter().nth(pick).unwrap().op);
                }
            }
        }
        assert!(checked > 10_000, "checked {checked} moves");
    }
}
