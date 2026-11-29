//! Shared wording for rules pages and move explanations.

use crate::card::{Card, Suit};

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

pub fn capitalized(text: &str) -> String {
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

/// "ace", "8", "queen".
pub fn rank(rank: u8) -> &'static str {
    Card {
        id: 0,
        suit: Suit::Clubs,
        rank,
    }
    .rank()
}

/// "a club", "a heart".
pub fn one(suit: Suit) -> &'static str {
    ["a club", "a diamond", "a heart", "a spade"][suit as usize]
}
