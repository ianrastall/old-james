//! Rules pages for Hearts, Spades and Bridge, and the reasons a card cannot
//! be played. The person always sits South.

use super::{Game, Mode, Phase, Rules, SEATS};
use crate::card::{Card, Suit};
use crate::words::one;
use crate::{Explanation, Section, because};

impl Rules {
    pub fn sections(&self) -> Vec<Section> {
        let target = self.target.unwrap_or_default();
        let partnerships = "Four players in two partnerships, North–South and East–West, each get 13 cards from one 52-card pack. You sit South.";
        let follow = (
            "follow",
            "Follow the suit led if you can. If you cannot, play any card.".to_string(),
        );
        match self.mode {
            Mode::Hearts => vec![
                Section {
                    heading: "Deal",
                    rules: vec![
                        ("deal", "Four players, each playing for themselves, get 13 cards each from one 52-card pack. You sit South.".into()),
                        ("pass", "Before play, each player passes three cards: to the left on the first deal, to the right on the second, across on the third, and none on the fourth. The cycle then repeats.".into()),
                    ],
                },
                Section {
                    heading: "Play",
                    rules: vec![
                        ("lead.two_of_clubs", "The player holding the 2 of clubs leads it to the first trick.".into()),
                        follow,
                        ("first_trick", "On the first trick, a player who cannot follow suit may not play a heart or the queen of spades unless they hold nothing else.".into()),
                        ("hearts.broken", "Hearts cannot be led until a heart or the queen of spades has been played, unless the leader holds only hearts.".into()),
                        ("trick", "The highest card of the suit led wins the trick, and its winner leads the next one.".into()),
                    ],
                },
                Section {
                    heading: "Scoring",
                    rules: vec![
                        ("points", "Each heart taken counts 1 point and the queen of spades 13.".into()),
                        ("moon", "A player who takes all 26 points shoots the moon: they score nothing and every other player scores 26.".into()),
                        ("goal", format!("When a player reaches {target} points, the game ends and the lowest score wins.")),
                    ],
                },
            ],
            Mode::Spades => vec![
                Section {
                    heading: "Deal",
                    rules: vec![("deal", partnerships.into())],
                },
                Section {
                    heading: "Bidding",
                    rules: vec![
                        ("bid", "Each player bids the number of tricks they expect to take, from 1 to 13, or nil. Partners' bids are added together. The first bidder moves one seat to the left each deal.".into()),
                        ("nil", "A nil bid is a promise to take no tricks at all.".into()),
                    ],
                },
                Section {
                    heading: "Play",
                    rules: vec![
                        ("lead", "The first bidder leads the first trick.".into()),
                        follow,
                        ("trump", "Spades are trump. The highest spade wins the trick or, if none was played, the highest card of the suit led. The winner leads the next trick.".into()),
                        ("spades.broken", "Spades cannot be led until a spade has been played, unless the leader holds only spades.".into()),
                    ],
                },
                Section {
                    heading: "Scoring",
                    rules: vec![
                        ("contract", "A side that takes at least its bid scores 10 for each trick bid and 1 for each extra trick. A side that falls short loses 10 for each trick bid.".into()),
                        ("nil.score", "A nil scores 100 if the player takes no tricks and loses 100 if they take any. Tricks taken by a nil bidder do not count toward the partner's bid; each counts as an extra trick.".into()),
                        ("bags", "Every 10 extra tricks a side collects cost it 100 points.".into()),
                        ("goal", format!("The first side to reach {target} points wins. If both sides reach it on the same deal, the higher score wins; if the scores are equal, play continues.")),
                    ],
                },
            ],
            Mode::Bridge => vec![
                Section {
                    heading: "Deal",
                    rules: vec![(
                        "deal",
                        format!("{partnerships} The dealer moves one seat to the left each board, and vulnerability follows the standard 16-board cycle."),
                    )],
                },
                Section {
                    heading: "Auction",
                    rules: vec![
                        ("auction.bids", "Starting with the dealer, each player passes or bids. A bid names a number of tricks above six, from 1 to 7, and a strain: clubs, diamonds, hearts, spades or no trump, in that order. Each bid must be higher than the last: a higher number, or the same number in a higher strain.".into()),
                        ("auction.double", "A player may double the opponents' last bid, and a doubled side may redouble. Any new bid cancels a double or redouble.".into()),
                        ("auction.end", "Three passes in a row after a bid end the auction. If all four players pass at the start, the board is passed out and scores nothing.".into()),
                        ("declarer", "The declarer is the player on the winning side who first bid the final strain. The declarer's partner is dummy.".into()),
                    ],
                },
                Section {
                    heading: "Play",
                    rules: vec![
                        ("lead", "The player on the declarer's left leads the first trick.".into()),
                        ("dummy", "After the opening lead, dummy's cards are shown face up and the declarer plays them as well as their own. When North is declarer, North plays your cards.".into()),
                        follow,
                        ("trump", "The highest trump wins the trick or, if none was played, the highest card of the suit led. In no trump there is no trump suit. The winner leads the next trick.".into()),
                    ],
                },
                Section {
                    heading: "Scoring",
                    rules: vec![
                        ("score", "Each board is scored on its own with duplicate scoring: trick points for the contract, a game or part-score bonus, slam bonuses, overtricks, undertricks, and a bonus for making a doubled or redoubled contract.".into()),
                        ("goal", "There is no target score. Each side's points add up across boards.".into()),
                    ],
                },
            ],
        }
    }
}

impl Game {
    /// Why the person cannot play this card now, or `None` when they can or
    /// there is nothing to explain. The destination is always the trick.
    pub fn explain(&self, _source: u32, card: u32, _destination: u32) -> Option<Explanation> {
        if card == 0 || matches!(self.phase, Phase::Between | Phase::Finished) {
            return None;
        }
        let seat = self
            .hands
            .iter()
            .position(|hand| hand.iter().any(|c| c.id == card))?;
        let card = *self.hands[seat].iter().find(|c| c.id == card)?;
        if self.phase == Phase::Play && self.declarer == Some(2) && seat == 0 {
            return because(
                "dummy",
                "North is declarer, so North plays your cards as dummy.",
            );
        }
        if self.actor() != 0 {
            return because("turn", format!("It is {}'s turn.", SEATS[self.actor()]));
        }
        match self.phase {
            Phase::Bid => because(
                if self.rules.mode == Mode::Bridge {
                    "auction.bids"
                } else {
                    "bid"
                },
                "Choose a bid in the Actions list first.",
            ),
            Phase::Pass | Phase::Between | Phase::Finished => None,
            Phase::Play if seat != self.turn => because(
                "dummy",
                if self.turn == 0 {
                    "Play from your own hand this trick.".to_string()
                } else {
                    format!("Play from dummy, {}, this trick.", SEATS[self.turn])
                },
            ),
            Phase::Play => self.why_not(card),
        }
    }

    /// Why the seat to play cannot play `card`, or `None` when it can.
    pub(super) fn why_not(&self, card: Card) -> Option<Explanation> {
        let hand = &self.hands[self.turn];
        if self.legal_cards(hand).contains(&card) {
            return None;
        }
        if let Some((_, lead)) = self.trick.first() {
            if card.suit != lead.suit && hand.iter().any(|c| c.suit == lead.suit) {
                return because(
                    "follow",
                    format!(
                        "You must follow suit and play {} while you have one.",
                        one(lead.suit)
                    ),
                );
            }
            return because(
                "first_trick",
                "Points cannot be played on the first trick while you have another card: play something other than a heart or the queen of spades.",
            );
        }
        match self.rules.mode {
            Mode::Hearts if self.tricks.iter().all(|&n| n == 0) => because(
                "lead.two_of_clubs",
                "The 2 of clubs must lead the first trick.",
            ),
            Mode::Hearts if card.suit == Suit::Hearts => because(
                "hearts.broken",
                "Hearts have not been broken yet, so lead another suit.",
            ),
            Mode::Spades if card.suit == Suit::Spades => because(
                "spades.broken",
                "Spades have not been broken yet, so lead another suit.",
            ),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trick::HAND;

    fn rules(mode: Mode) -> Rules {
        Rules {
            mode,
            target: (mode != Mode::Bridge).then_some(100),
        }
    }

    #[test]
    fn every_refused_card_is_explained_and_no_legal_one_is() {
        let mut checked = 0;
        for mode in [Mode::Hearts, Mode::Spades, Mode::Bridge] {
            for seed in 0..12 {
                let mut game = Game::new(rules(mode), seed);
                let mut state = seed.wrapping_mul(6_364_136_223_846_793_005) | 1;
                for _ in 0..200 {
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
    fn the_person_is_told_whose_turn_it_is() {
        let mut game = Game::new(rules(Mode::Spades), 3);
        while game.actor() == 0 {
            let choice = game.choices().into_iter().next().unwrap();
            game.apply(choice.op);
        }
        let card = game.hands[0][0];
        let reason = game.explain(HAND, card.id, 0).unwrap();
        assert_eq!(reason.rule, "turn");
        assert_eq!(
            reason.text,
            format!("It is {}'s turn.", SEATS[game.actor()])
        );
    }

    #[test]
    fn hearts_names_the_suit_to_follow() {
        let mut game = Game::new(rules(Mode::Hearts), 1);
        let club = Card {
            id: 1001,
            suit: Suit::Clubs,
            rank: 5,
        };
        let heart = Card {
            id: 1002,
            suit: Suit::Hearts,
            rank: 9,
        };
        game.phase = Phase::Play;
        game.turn = 0;
        game.hands[0] = vec![club, heart];
        game.trick = vec![(
            3,
            Card {
                id: 1003,
                suit: Suit::Clubs,
                rank: 2,
            },
        )];
        let reason = game.explain(HAND, heart.id, 0).unwrap();
        assert_eq!(reason.rule, "follow");
        assert_eq!(
            reason.text,
            "You must follow suit and play a club while you have one."
        );
    }

    #[test]
    fn rules_pages_have_text() {
        for mode in [Mode::Hearts, Mode::Spades, Mode::Bridge] {
            for section in rules(mode).sections() {
                for (id, text) in section.rules {
                    assert!(text.ends_with('.') && !text.contains('{'), "{id}");
                }
            }
        }
    }
}
