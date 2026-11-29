//! The Blackjack rules page, with the starting chips and bet taken from the
//! ruleset.

use super::Rules;
use crate::Section;

impl Rules {
    pub fn sections(&self) -> Vec<Section> {
        let (stack, bet) = (self.stack, self.bet);
        vec![
            Section {
                heading: "Deal",
                rules: vec![
                    ("deal", format!("You play against the dealer with {stack} play chips and a fixed bet of {bet} a round. Each round uses a freshly shuffled 52-card pack. You and the dealer get two cards each; one of the dealer's cards is face down.")),
                    ("values", "Aces count 1 or 11, face cards 10 and other cards their number. A hand's total is the sum, counting an ace as 11 when that does not take it past 21.".into()),
                ],
            },
            Section {
                heading: "Your turn",
                rules: vec![
                    ("hit", "Hit to take another card, or stand to keep your total. A total over 21 busts and loses.".into()),
                    ("double", "On your first two cards you may double down: double your bet and take exactly one more card.".into()),
                    ("split", "On your first two cards, if they are the same rank, you may split them into two hands with a second bet. Split aces get one card each. A 21 on a split hand pays as an ordinary win, not a blackjack.".into()),
                    ("chips", "Doubling and splitting need enough chips for the extra bet.".into()),
                ],
            },
            Section {
                heading: "Dealer and payouts",
                rules: vec![
                    ("naturals", "A two-card 21 is a blackjack. If you or the dealer has one, the round ends at once: your blackjack pays 3 to 2, the dealer's beats any other hand, and two blackjacks tie.".into()),
                    ("dealer", "Otherwise the dealer turns over the face-down card and draws until reaching 17 or more, and stands on every 17, including a soft 17.".into()),
                    ("payout", "A higher total than the dealer's, or a dealer bust, pays 1 to 1. A tie returns your bet.".into()),
                    ("rounds", "After each round, deal the next hand to continue with your balance. New game resets the balance.".into()),
                ],
            },
        ]
    }
}
