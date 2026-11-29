//! Rules pages for Euchre and Pinochle, and the reasons a card cannot be
//! played. The person always sits South.

use super::{Game, Mode, Phase, Rules, SEATS};
use crate::card::Card;
use crate::words::one;
use crate::{Explanation, Section, because};

impl Rules {
    pub fn sections(&self) -> Vec<Section> {
        let target = self.target;
        let goal = (
            "goal",
            format!("The first side to reach {target} points wins."),
        );
        match self.mode {
            Mode::Euchre => vec![
                Section {
                    heading: "Deal",
                    rules: vec![
                        ("deal", "Four players in two partnerships, North–South and East–West, play with a 24-card pack: the 9, 10, jack, queen, king and ace of each suit. Each player gets five cards and the next card is turned up. You sit South, and the deal moves one seat to the left each hand.".into()),
                    ],
                },
                Section {
                    heading: "Trump",
                    rules: vec![
                        ("order", "Starting on the dealer's left, each player may order up the upcard's suit as trump or pass. If someone orders it up, the dealer takes the upcard and discards another card.".into()),
                        ("call", "If all four pass, each player in turn may name a different suit as trump or pass. If all four pass again, the hand is thrown in with no score.".into()),
                        ("alone", "The player who chose trump may play alone, and their partner sits out the hand.".into()),
                        ("bowers", "The jack of trump is the highest trump, followed by the other jack of the same color, which counts as a trump for the hand. Then come the ace, king, queen, 10 and 9 of trump.".into()),
                    ],
                },
                Section {
                    heading: "Play",
                    rules: vec![
                        ("lead", "The player on the dealer's left leads the first trick.".into()),
                        ("follow", "Follow the suit led if you can, counting the jack of the same color as a trump. If you cannot, play any card.".into()),
                        ("trick", "The highest trump wins the trick or, if none was played, the highest card of the suit led. The winner leads the next trick.".into()),
                    ],
                },
                Section {
                    heading: "Scoring",
                    rules: vec![
                        ("score", "The side that chose trump scores 1 point for three or four tricks and 2 for all five, or 4 for all five when playing alone. If it takes fewer than three tricks, the other side scores 2.".into()),
                        goal,
                    ],
                },
            ],
            Mode::Pinochle => vec![
                Section {
                    heading: "Deal",
                    rules: vec![
                        ("deal", "Four players in two partnerships, North–South and East–West, play with a 48-card pack: two each of the 9, jack, queen, king, 10 and ace in every suit. Each player gets 12 cards. You sit South, and the deal moves one seat to the left each hand.".into()),
                    ],
                },
                Section {
                    heading: "Bidding",
                    rules: vec![
                        ("bid", "Starting on the dealer's left, each player bids from 25 to 60, higher than the last bid, or passes. A player who passes is out of the auction. If nobody bids, the dealer takes the bid at 25.".into()),
                        ("name", "The winner of the bid names trump.".into()),
                        ("exchange", "The bidder's partner passes four cards to the bidder, who then passes four cards back.".into()),
                    ],
                },
                Section {
                    heading: "Meld",
                    rules: vec![
                        ("meld", "Each player's meld is shown and counted for them: a run of ace, 10, king, queen and jack of trump 15, or 150 for two; a royal marriage, the king and queen of trump, 4; any other marriage 2; each 9 of trump 1; aces around, one of each suit, 10, or 100 for two of each; kings around 8 or 80; queens around 6 or 60; jacks around 4 or 40; a pinochle, the queen of spades and jack of diamonds, 4, or 30 for two.".into()),
                    ],
                },
                Section {
                    heading: "Play",
                    rules: vec![
                        ("lead", "The bidder leads the first trick.".into()),
                        ("follow", "Follow the suit led if you can.".into()),
                        ("beat", "When you can follow or trump, you must play a card that beats the card winning the trick if you have one.".into()),
                        ("trump", "If you cannot follow suit, you must play a trump if you have one. If you have neither, play any card.".into()),
                        ("trick", "Cards rank ace, 10, king, queen, jack, 9. The highest trump wins the trick or, if none was played, the highest card of the suit led. Of two identical cards, the one played first wins. The winner leads the next trick.".into()),
                    ],
                },
                Section {
                    heading: "Scoring",
                    rules: vec![
                        ("counters", "Each ace, 10 and king taken counts 1 point, and the last trick 1 more.".into()),
                        ("meld.keep", "A side must take at least one trick to score its meld and counters.".into()),
                        ("contract", "If the bidding side's meld and counters reach its bid, it scores them; if not, it loses the amount of the bid. The other side scores its meld and counters.".into()),
                        (
                            "goal",
                            format!("The first side to reach {target} points wins. If both reach it on the same hand, the bidding side wins."),
                        ),
                    ],
                },
            ],
        }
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
        if self.phase == Phase::Play && self.out[0] {
            return because("alone", "North is playing alone, so you sit out this hand.");
        }
        if self.actor() != 0 {
            return because("turn", format!("It is {}'s turn.", SEATS[self.actor()]));
        }
        match self.phase {
            Phase::Order | Phase::Call => because(
                if self.phase == Phase::Order {
                    "order"
                } else {
                    "call"
                },
                "Choose trump or pass in the Actions list first.",
            ),
            Phase::Alone => because(
                "alone",
                "Choose whether to play alone in the Actions list first.",
            ),
            Phase::Bid => because("bid", "Choose a bid in the Actions list first."),
            Phase::Name => because("name", "Name trump in the Actions list first."),
            Phase::Discard if self.upcard.is_some_and(|up| up.id == card.id) => because(
                "order",
                "The dealer keeps the upcard and discards another card.",
            ),
            Phase::Play => self.why_not(card),
            _ => None,
        }
    }

    /// Why the seat to play cannot play `card`, or `None` when it can.
    pub(super) fn why_not(&self, card: Card) -> Option<Explanation> {
        let hand = &self.hands[self.turn];
        if self.legal(hand).contains(&card) {
            return None;
        }
        let (_, first) = self.trick.first()?;
        let lead = self.effective(*first);
        let trump = self.trump?;
        let followers: Vec<Card> = hand
            .iter()
            .copied()
            .filter(|c| self.effective(*c) == lead)
            .collect();
        if !followers.is_empty() && self.effective(card) != lead {
            let mut text = format!(
                "You must follow suit and play {} while you have one.",
                one(lead)
            );
            if let Some(bower) = followers
                .iter()
                .chain(std::iter::once(&card))
                .find(|c| self.effective(**c) != c.suit)
            {
                text.push_str(&format!(
                    " The {} counts as {} this hand.",
                    bower.name(),
                    one(trump)
                ));
            }
            return because("follow", text);
        }
        let winner = self.current_winner()?.1;
        if !followers.is_empty() {
            return because(
                "beat",
                format!(
                    "You must beat the {} with a higher {} if you can.",
                    winner.name(),
                    lead.name().trim_end_matches('s')
                ),
            );
        }
        if card.suit != trump {
            return because(
                "trump",
                format!(
                    "You have no {}, so you must play a trump: {}.",
                    lead.name(),
                    trump.name()
                ),
            );
        }
        because(
            "beat",
            format!(
                "You must beat the {} with a higher trump if you can.",
                winner.name()
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_refused_card_is_explained_and_no_legal_one_is() {
        let mut checked = 0;
        for mode in [Mode::Euchre, Mode::Pinochle] {
            for seed in 0..12 {
                let mut game = Game::new(Rules { mode, target: 30 }, seed);
                let mut state = seed.wrapping_mul(6_364_136_223_846_793_005) | 1;
                for _ in 0..300 {
                    if game.phase == Phase::Finished {
                        break;
                    }
                    let choices = game.choices();
                    if game.phase == Phase::Play {
                        for card in game.hands[game.turn].clone() {
                            let legal = choices.iter().any(|c| c.view.card == card.id);
                            assert_eq!(
                                game.why_not(card).is_none(),
                                legal,
                                "{mode:?} seed {seed}: {}",
                                card.name()
                            );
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
        }
        assert!(checked > 5_000, "checked {checked} cards");
    }

    #[test]
    fn rules_pages_have_text() {
        for mode in [Mode::Euchre, Mode::Pinochle] {
            for section in (Rules { mode, target: 10 }).sections() {
                for (id, text) in section.rules {
                    assert!(text.ends_with('.') && !text.contains('{'), "{id}");
                }
            }
        }
    }
}
