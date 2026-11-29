//! The Cribbage rules page and the reasons a card cannot be played. The
//! person is seat 0.

use super::{Game, NAMES, Phase, Rules, value};
use crate::card::Card;
use crate::{Explanation, Section, because};

impl Rules {
    pub fn sections(&self) -> Vec<Section> {
        let target = self.target;
        vec![
            Section {
                heading: "Deal",
                rules: vec![
                    ("deal", "Two players each get six cards from one 52-card pack. The first dealer is chosen at random, and the deal alternates.".into()),
                    ("crib", "Each player puts two cards into the crib, which belongs to the dealer.".into()),
                    ("starter", "The next card of the pack is turned up as the starter. If it is a jack, the dealer scores 2.".into()),
                ],
            },
            Section {
                heading: "Play",
                rules: vec![
                    ("peg.lead", "The player who is not the dealer plays first. Players take turns playing one card each, adding it to a running count. Aces count 1, face cards 10 and other cards their number.".into()),
                    ("peg.limit", "The count cannot go past 31. A player with no card that fits says Go, and the other player keeps playing while they can.".into()),
                    ("peg.points", "Making the count exactly 15 or 31 scores 2. A card of the same rank as the card before it scores 2 for a pair, 6 for three of a kind and 12 for four. A card that completes a run of three or more, in any order, scores 1 for each card in the run.".into()),
                    ("peg.last", "The last card played before the count starts again scores 1, unless it made 31. The count then restarts from zero, led by the player who did not play last, until all cards are played.".into()),
                ],
            },
            Section {
                heading: "Counting hands",
                rules: vec![
                    ("show.order", "After play, the non-dealer's hand is counted first, then the dealer's hand, then the crib, each with the starter as a fifth card.".into()),
                    ("show.points", "A hand scores 2 for each combination of cards that adds up to 15, 2 for each pair, 1 for each card in each run of three or more, 4 when all four hand cards are one suit or 5 when the starter matches too, and 1 for a jack of the starter's suit.".into()),
                    ("show.crib", "The crib scores a flush only when its four cards and the starter are all one suit.".into()),
                ],
            },
            Section {
                heading: "Goal",
                rules: vec![(
                    "goal",
                    format!("The first player to reach {target} points wins at once, even in the middle of play or counting."),
                )],
            },
        ]
    }
}

impl Game {
    /// Why the person cannot play this card now, or `None` when they can or
    /// there is nothing to explain.
    pub fn explain(&self, _source: u32, card: u32, _destination: u32) -> Option<Explanation> {
        if card == 0 || matches!(self.phase, Phase::Between | Phase::Finished) {
            return None;
        }
        let card = *self.hands[0].iter().find(|c| c.id == card)?;
        if self.actor() != 0 {
            return because("turn", format!("It is {}'s turn.", NAMES[self.actor()]));
        }
        match self.phase {
            Phase::Peg => self.why_not(card),
            _ => None,
        }
    }

    /// Why the seat to play cannot peg `card`, or `None` when it can.
    pub(super) fn why_not(&self, card: Card) -> Option<Explanation> {
        let total = self.count + value(card);
        (total > 31).then(|| Explanation {
            rule: "peg.limit",
            text: format!(
                "The {} would bring the count to {total}. The count cannot go past 31.",
                card.name()
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cribbage::Move;

    #[test]
    fn every_refused_card_is_explained_and_no_legal_one_is() {
        let mut checked = 0;
        for seed in 0..30 {
            let mut game = Game::new(Rules { target: 121 }, seed);
            let mut state = seed.wrapping_mul(6_364_136_223_846_793_005) | 1;
            for _ in 0..400 {
                if game.phase == Phase::Finished {
                    break;
                }
                let choices = game.choices();
                if game.phase == Phase::Peg {
                    for card in game.hands[game.turn].clone() {
                        let legal = choices.iter().any(|c| c.op == Move::Play(card.id));
                        assert_eq!(game.why_not(card).is_none(), legal, "seed {seed}");
                        checked += 1;
                    }
                }
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let pick = (state >> 33) as usize % choices.len();
                game.apply(choices.into_iter().nth(pick).unwrap().op);
            }
        }
        assert!(checked > 2_000, "checked {checked} cards");
    }
}
