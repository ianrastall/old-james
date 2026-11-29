//! Rules pages for the four poker variants, with the stack, blinds, ante and
//! betting limit taken from the ruleset.

use super::{Rules, Variant};
use crate::Section;
use crate::words::number;

impl Rules {
    pub fn sections(&self) -> Vec<Section> {
        let small = self.small_blind;
        let big = small * 2;
        let small_bet = small * 2;
        let big_bet = small * 4;
        let stack = self.stack;
        let wagers = number(self.max_wagers as usize);
        let deal = match self.variant {
            Variant::Holdem => {
                "Each player gets two private cards. Five community cards are dealt face up in three rounds: three on the flop, one on the turn and one on the river."
            }
            Variant::Omaha => {
                "Each player gets four private cards. Five community cards are dealt face up in three rounds: three on the flop, one on the turn and one on the river."
            }
            Variant::Draw => "Each player gets five private cards.",
            Variant::Stud => {
                "Each player gets two cards face down and one face up. Three more cards follow face up, one at a time, and a seventh card face down."
            }
        };
        let mut setup = vec![
            (
                "match",
                format!(
                    "Two players, you and Old James, each start with {stack} play chips. The match ends when a player runs out of chips."
                ),
            ),
            ("deal", deal.to_string()),
        ];
        let forced = if self.variant == Variant::Stud {
            (
                "ante",
                format!(
                    "Both players ante {} before the deal. On third street, the player with the lowest face-up card must bring in for {small} or complete to {small_bet}. Aces are high, and equal ranks are ordered clubs, diamonds, hearts, spades, from low to high.",
                    self.ante
                ),
            )
        } else {
            (
                "blinds",
                format!(
                    "The button alternates each hand. The button posts a small blind of {small} and the other player a big blind of {big}."
                ),
            )
        };
        setup.push(forced);
        let order = match self.variant {
            Variant::Holdem | Variant::Omaha => {
                "The button acts first before the flop. The other player acts first on the flop, turn and river."
            }
            Variant::Draw => {
                "The button acts first before the draw. Then each player may replace any number of their cards, from none to all five, once; the other player draws first and acts first in the second betting round."
            }
            Variant::Stud => {
                "After the bring-in round, the player whose face-up cards make the stronger hand acts first."
            }
        };
        let sizes = match self.variant {
            Variant::Holdem | Variant::Omaha => format!(
                "Bets and raises are {small_bet} before the flop and on the flop, and {big_bet} on the turn and river."
            ),
            Variant::Draw => {
                format!("Bets and raises are {small_bet} before the draw and {big_bet} after it.")
            }
            Variant::Stud => format!(
                "Bets and raises are {small_bet} on third and fourth streets and {big_bet} from fifth street on."
            ),
        };
        let showdown = match self.variant {
            Variant::Holdem => {
                "At the showdown, each player makes the best five-card hand from their two cards and the five community cards, using any combination."
            }
            Variant::Omaha => {
                "At the showdown, each player makes the best five-card hand from exactly two of their four cards and exactly three community cards."
            }
            Variant::Draw => "At the showdown, the better five-card hand wins.",
            Variant::Stud => {
                "At the showdown, each player makes the best five-card hand from their seven cards."
            }
        };
        vec![
            Section {
                heading: "Deal",
                rules: setup,
            },
            Section {
                heading: "Betting",
                rules: vec![
                    ("order", order.to_string()),
                    ("limit", format!("{sizes} At most {wagers} bets and raises are allowed in each betting round.")),
                    ("actions", "On your turn you may fold, check or call, or bet or raise. Folding gives up the pot.".to_string()),
                    ("all_in", "Nobody bets or calls more chips than they have. Once a player has no chips left, the remaining cards are dealt without further betting.".to_string()),
                ],
            },
            Section {
                heading: "Showdown",
                rules: vec![
                    ("showdown", showdown.to_string()),
                    ("ranking", "Hands rank, from high to low: straight flush, four of a kind, full house, flush, straight, three of a kind, two pair, one pair, high card. An ace counts high, or low in a 5-4-3-2-A straight.".to_string()),
                    ("split", "Equal hands split the pot.".to_string()),
                ],
            },
        ]
    }
}
