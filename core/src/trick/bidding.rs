//! Built-in Bridge bidding: a small natural system.
//!
//! Openings: 1NT 15–17 balanced, 2NT 20–21 balanced, one of a suit with
//! 12–21 (five-card majors, otherwise the longer minor), weak twos with a
//! six-card suit and 5–10, three-level preempts with seven cards. Responses
//! and overcalls are natural; a hand of 17 or more points too strong to
//! overcall doubles, and partner must bid. After that each seat estimates the partnership's
//! strength and fits from what partner's calls have shown and bids the
//! contract the partnership can expect to make: game at 25 points, slam at 33.
//!
//! Every call's meaning is read back with the same rules, so a seat's picture
//! of the other hands matches how those hands were bid. The card play uses
//! these pictures too when it deals the unseen cards.

use super::{Game, Move};
use crate::Advice;
use crate::card::Card;
use crate::words::{list, number};

const NT: usize = 4;
const CLUBS: usize = 0;
const DIAMONDS: usize = 1;
const HEARTS: usize = 2;
const SPADES: usize = 3;

fn value(level: u8, strain: usize) -> u8 {
    (level - 1) * 5 + strain as u8
}

fn level_of(value: u8) -> u8 {
    value / 5 + 1
}

fn strain_of(value: u8) -> usize {
    usize::from(value % 5)
}

fn major(strain: usize) -> bool {
    matches!(strain, HEARTS | SPADES)
}

pub fn points(card: Card) -> u8 {
    match card.rank {
        1 => 4,
        13 => 3,
        12 => 2,
        11 => 1,
        _ => 0,
    }
}

/// What a seat's calls have shown about its original thirteen cards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    pub hcp: (u8, u8),
    pub len: [(u8, u8); 4],
}

impl Default for Picture {
    fn default() -> Self {
        Self {
            hcp: (0, 37),
            len: [(0, 13); 4],
        }
    }
}

impl Picture {
    fn hcp(&mut self, lo: u8, hi: u8) {
        let (a, b) = (self.hcp.0.max(lo), self.hcp.1.min(hi));
        // A call that contradicts earlier ones is taken at its word.
        self.hcp = if a <= b { (a, b) } else { (lo, hi) };
    }

    fn at_least(&mut self, suit: usize, n: u8) {
        let (lo, hi) = self.len[suit];
        self.len[suit] = (lo.max(n), hi.max(n));
    }

    fn at_most(&mut self, suit: usize, n: u8) {
        let (lo, hi) = self.len[suit];
        self.len[suit] = (lo.min(n), hi.min(n));
    }

    fn balanced(&mut self) {
        for suit in 0..4 {
            self.at_least(suit, 2);
            self.at_most(suit, 5);
        }
    }

    /// A working estimate of the strength: the low end plus a share of the range.
    /// An unlimited range counts as little more than its minimum.
    fn estimate(&self) -> f32 {
        let (lo, hi) = self.hcp;
        let share = match hi - lo {
            0..=6 => 0.5,
            7..=12 => 0.35,
            _ => return f32::from(lo) + 2.0,
        };
        f32::from(lo) + share * f32::from(hi - lo)
    }

    /// Length to count on, assuming two cards in a suit nothing is known about.
    fn expected_len(&self, suit: usize) -> u8 {
        let (lo, hi) = self.len[suit];
        lo.max(2).min(hi)
    }

    /// Whether a dealt hand agrees with the picture.
    pub fn fits(&self, hand: &Hand) -> bool {
        (self.hcp.0..=self.hcp.1).contains(&hand.hcp)
            && (0..4).all(|s| (self.len[s].0..=self.len[s].1).contains(&hand.len[s]))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub hcp: u8,
    pub len: [u8; 4],
}

impl Hand {
    pub fn new(cards: impl IntoIterator<Item = Card>) -> Self {
        let mut hand = Self {
            hcp: 0,
            len: [0; 4],
        };
        for card in cards {
            hand.hcp += points(card);
            hand.len[card.suit as usize] += 1;
        }
        hand
    }

    fn balanced(&self) -> bool {
        self.len.iter().all(|&n| (2..=5).contains(&n))
            && self.len.iter().filter(|&&n| n == 2).count() <= 1
    }

    /// No singleton or void.
    fn flat(&self) -> bool {
        self.len.iter().all(|&n| n >= 2)
    }

    fn longest(&self) -> usize {
        // Ties go to the higher-ranking suit.
        (0..4).rev().max_by_key(|&s| (self.len[s], s)).unwrap()
    }

    fn opening_suit(&self) -> usize {
        let (h, s) = (self.len[HEARTS], self.len[SPADES]);
        if s.max(h) >= 5 {
            return if s >= h { SPADES } else { HEARTS };
        }
        let (c, d) = (self.len[CLUBS], self.len[DIAMONDS]);
        if d > c || (d == c && d >= 4) {
            DIAMONDS
        } else {
            CLUBS
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Situation {
    Opening,
    /// Partner opened and this is the seat's first call since.
    Response {
        opening: u8,
        interfered: bool,
    },
    /// The other side opened and this side has not bid.
    Overcall,
    /// Partner overcalled and this seat has not bid.
    Advance {
        overcall: u8,
    },
    Later,
}

fn situation(calls: &[(usize, Move)], seat: usize) -> Situation {
    let bid = |m: &Move| matches!(m, Move::Bid(_) | Move::Double | Move::Redouble);
    let Some(open_at) = calls.iter().position(|(_, m)| matches!(m, Move::Bid(_))) else {
        return Situation::Opening;
    };
    let (opener, Move::Bid(opening)) = calls[open_at] else {
        unreachable!()
    };
    let partner = (seat + 2) % 4;
    let acted = |s: usize| calls.iter().any(|(who, m)| *who == s && bid(m));
    if opener == partner {
        if acted(seat) {
            return Situation::Later;
        }
        let interfered = calls[open_at + 1..]
            .iter()
            .any(|(who, m)| who % 2 != seat % 2 && bid(m));
        return Situation::Response {
            opening,
            interfered,
        };
    }
    if opener % 2 == seat % 2 {
        return Situation::Later;
    }
    match (acted(seat), acted(partner)) {
        (false, false) => Situation::Overcall,
        (false, true) => calls
            .iter()
            .find_map(|(who, m)| match m {
                Move::Bid(v) if *who == partner => Some(Situation::Advance { overcall: *v }),
                _ => None,
            })
            .unwrap_or(Situation::Later),
        _ => Situation::Later,
    }
}

/// What each seat's calls have shown so far.
pub fn pictures(calls: &[(usize, Move)]) -> [Picture; 4] {
    let mut pictures = [Picture::default(); 4];
    for (i, &(seat, call)) in calls.iter().enumerate() {
        read(&calls[..i], seat, call, &mut pictures);
    }
    pictures
}

fn bid_by(calls: &[(usize, Move)], seat: usize, strain: usize) -> bool {
    calls
        .iter()
        .any(|(who, m)| *who == seat && matches!(m, Move::Bid(v) if strain_of(*v) == strain))
}

fn current(calls: &[(usize, Move)]) -> Option<(usize, u8, bool)> {
    let mut contract = None;
    for &(seat, m) in calls {
        match m {
            Move::Bid(v) => contract = Some((seat, v, false)),
            Move::Double | Move::Redouble => {
                if let Some(c) = contract.as_mut() {
                    c.2 = true;
                }
            }
            _ => {}
        }
    }
    contract
}

/// Reads one call into the caller's picture.
fn read(prior: &[(usize, Move)], seat: usize, call: Move, pictures: &mut [Picture; 4]) {
    let partner_estimate = pictures[(seat + 2) % 4].estimate();
    let p = &mut pictures[seat];
    match (situation(prior, seat), call) {
        (Situation::Opening, Move::Pass) => p.hcp(0, 11),
        (Situation::Opening, Move::Bid(v)) => {
            let (level, strain) = (level_of(v), strain_of(v));
            match (level, strain) {
                (1, NT) => {
                    p.hcp(15, 17);
                    p.balanced();
                }
                (2, NT) => {
                    p.hcp(20, 21);
                    p.balanced();
                }
                (1, s) => {
                    p.hcp(11, 21);
                    p.at_least(s, if major(s) { 5 } else { 3 });
                    if !major(s) {
                        p.at_most(HEARTS, 4);
                        p.at_most(SPADES, 4);
                    }
                }
                (2, s) => {
                    p.hcp(5, 10);
                    p.at_least(s, 6);
                }
                (_, s) if s != NT => {
                    p.hcp(5, 10);
                    p.at_least(s, 7);
                }
                _ => {}
            }
        }
        (
            Situation::Response {
                opening,
                interfered: false,
            },
            call,
        ) => read_response(opening, call, p),
        (Situation::Overcall, Move::Double) => p.hcp(17, 37),
        (Situation::Overcall, Move::Bid(v)) => match (level_of(v), strain_of(v)) {
            (_, NT) => {
                p.hcp(15, 19);
                p.balanced();
            }
            (1, s) => {
                p.hcp(8, 16);
                p.at_least(s, 5);
            }
            (_, s) => {
                p.hcp(11, 16);
                p.at_least(s, 5);
            }
        },
        (Situation::Advance { overcall }, Move::Bid(v)) => {
            let (s, os) = (strain_of(v), strain_of(overcall));
            if s == os && s != NT {
                p.at_least(s, 3);
                p.hcp(6, 37);
            } else if s == NT {
                p.hcp(10, 37);
            } else {
                p.hcp(10, 37);
                p.at_least(s, 5);
            }
        }
        (Situation::Later, Move::Bid(v)) => {
            let s = strain_of(v);
            let partner = (seat + 2) % 4;
            // `later` bids by the partnership total; read the total back.
            let need = |total: f32| (total - partner_estimate).ceil().clamp(0.0, 37.0) as u8;
            let below = |total: f32| need(total).saturating_sub(1);
            match (level_of(v), s) {
                (1, NT) => p.hcp(0, below(23.0)),
                (2, NT) => p.hcp(need(23.0).min(below(25.0)), below(25.0)),
                (3, NT) => p.hcp(need(25.0).min(below(33.0)), below(33.0)),
                (4, s) if major(s) => p.hcp(need(25.0).min(below(33.0)), below(33.0)),
                (5, s) if s != NT => p.hcp(need(25.0).min(below(33.0)), below(33.0)),
                (6..=7, _) => p.hcp(need(33.0), 37),
                _ => {}
            }
            if s != NT {
                if bid_by(prior, partner, s) {
                    p.at_least(s, 3);
                } else if bid_by(prior, seat, s) {
                    p.at_least(s, 5);
                } else {
                    p.at_least(s, 4);
                }
            }
        }
        _ => {}
    }
}

fn read_response(opening: u8, call: Move, p: &mut Picture) {
    let (ol, os) = (level_of(opening), strain_of(opening));
    let Move::Bid(v) = call else {
        if call == Move::Pass {
            p.hcp(
                0,
                match (ol, os) {
                    (1, NT) => 7,
                    (2, NT) => 4,
                    (1, _) => 5,
                    _ => 15,
                },
            );
        }
        return;
    };
    let (level, strain) = (level_of(v), strain_of(v));
    match (ol, os) {
        (1, NT) => match (level, strain) {
            (2, NT) => p.hcp(8, 9),
            (2, s) => {
                p.hcp(0, 7);
                p.at_least(s, if s == CLUBS { 6 } else { 5 });
            }
            (3, NT) => {
                p.hcp(10, 17);
            }
            (3, s) => {
                p.hcp(10, 37);
                p.at_least(s, 5);
            }
            (4, s) if s != NT => {
                p.hcp(10, 15);
                p.at_least(s, 6);
            }
            (6, NT) => p.hcp(18, 37),
            _ => {}
        },
        (2, NT) => match (level, strain) {
            (3, NT) => p.hcp(5, 11),
            (3, s) => {
                p.hcp(5, 37);
                p.at_least(s, 5);
            }
            (6, NT) => p.hcp(12, 37),
            _ => {}
        },
        (1, os) => {
            if strain == os {
                p.at_least(os, if major(os) { 3 } else { 4 });
                match level {
                    2 => p.hcp(6, 9),
                    3 => p.hcp(10, 12),
                    _ => p.hcp(13, 37),
                }
            } else if strain == NT {
                if major(os) {
                    p.at_most(os, 2);
                }
                match level {
                    1 => p.hcp(6, 10),
                    2 => {
                        p.hcp(11, 12);
                        p.balanced();
                    }
                    _ => {
                        p.hcp(13, 37);
                        p.balanced();
                    }
                }
            } else if level == 1 {
                p.hcp(6, 37);
                p.at_least(strain, 4);
            } else {
                p.hcp(11, 37);
                p.at_least(strain, if strain == HEARTS { 5 } else { 4 });
            }
        }
        (_, os) => {
            if strain == os || strain == NT {
                p.hcp(16, 37);
            }
        }
    }
}

/// The call this seat should make.
pub fn choose(cards: &[Card], seat: usize, calls: &[(usize, Move)]) -> Move {
    let hand = Hand::new(cards.iter().copied());
    let call = match situation(calls, seat) {
        Situation::Opening => opening(&hand, calls.len()),
        Situation::Response {
            opening,
            interfered: false,
        } => respond(&hand, opening),
        Situation::Overcall => overcall(&hand, calls),
        Situation::Advance { overcall } => advance(&hand, overcall, calls),
        _ => None,
    }
    .unwrap_or_else(|| later(&hand, seat, calls));
    // Only legal calls leave here.
    let top = current(calls);
    match call {
        Move::Bid(v) if top.is_none_or(|(_, t, _)| v > t) && v < 35 => call,
        Move::Double
            if top.is_some_and(|(owner, _, doubled)| owner % 2 != seat % 2 && !doubled) =>
        {
            call
        }
        _ => Move::Pass,
    }
}

fn opening(hand: &Hand, position: usize) -> Option<Move> {
    let hcp = hand.hcp;
    let mut lengths = hand.len;
    lengths.sort_unstable_by(|a, b| b.cmp(a));
    if hand.balanced() && (15..=17).contains(&hcp) {
        return Some(Move::Bid(value(1, NT)));
    }
    if hand.balanced() && (20..=21).contains(&hcp) {
        return Some(Move::Bid(value(2, NT)));
    }
    if hcp >= 12 || (hcp == 11 && hcp + lengths[0] + lengths[1] >= 20) {
        return Some(Move::Bid(value(1, hand.opening_suit())));
    }
    let long = hand.longest();
    if (5..=10).contains(&hcp) && position < 3 {
        match hand.len[long] {
            6 => return Some(Move::Bid(value(2, long))),
            n if n >= 7 => return Some(Move::Bid(value(3, long))),
            _ => {}
        }
    }
    Some(Move::Pass)
}

fn respond(hand: &Hand, opening: u8) -> Option<Move> {
    let (ol, os) = (level_of(opening), strain_of(opening));
    let hcp = hand.hcp;
    let len = hand.len;
    let bid = |level, strain| Some(Move::Bid(value(level, strain)));
    match (ol, os) {
        (1, NT) => {
            let m = if len[SPADES] >= len[HEARTS] {
                SPADES
            } else {
                HEARTS
            };
            if hcp >= 18 {
                return bid(6, NT);
            }
            if hcp >= 10 {
                if len[m] >= 6 && hcp <= 15 {
                    return bid(4, m);
                }
                if len[m] >= 5 {
                    return bid(3, m);
                }
                return bid(3, NT);
            }
            if hcp >= 8 {
                return bid(2, NT);
            }
            let long = hand.longest();
            if len[long] >= 5 && (long != CLUBS || len[long] >= 6) {
                return bid(2, long);
            }
            Some(Move::Pass)
        }
        (2, NT) => {
            let m = if len[SPADES] >= len[HEARTS] {
                SPADES
            } else {
                HEARTS
            };
            if hcp >= 12 {
                bid(6, NT)
            } else if hcp >= 5 && len[m] >= 5 {
                bid(3, m)
            } else if hcp >= 5 {
                bid(3, NT)
            } else {
                Some(Move::Pass)
            }
        }
        (1, os) => {
            if hcp < 6 {
                return Some(Move::Pass);
            }
            let raise = |hcp: u8| match hcp {
                6..=9 => bid(2, os),
                10..=12 => bid(3, os),
                _ => bid(4, os),
            };
            if major(os) && len[os] >= 3 {
                return raise(hcp);
            }
            if !major(os) {
                // A four-card major comes first, at the one level.
                if len[SPADES] >= 5 && len[SPADES] >= len[HEARTS] {
                    return bid(1, SPADES);
                }
                if len[HEARTS] >= 4 {
                    return bid(1, HEARTS);
                }
                if len[SPADES] >= 4 {
                    return bid(1, SPADES);
                }
                if os == CLUBS && len[DIAMONDS] >= 4 {
                    return bid(1, DIAMONDS);
                }
                if len[os] >= if os == CLUBS { 5 } else { 4 } && hcp <= 12 {
                    return raise(hcp);
                }
            } else if os == HEARTS && len[SPADES] >= 4 {
                return bid(1, SPADES);
            }
            if hcp >= 11 && !hand.balanced() {
                // A new suit at the two level, below the opening suit.
                let candidate = (0..os)
                    .rev()
                    .filter(|&s| len[s] >= if s == HEARTS { 5 } else { 4 })
                    .max_by_key(|&s| (len[s], s));
                if let Some(s) = candidate {
                    return bid(2, s);
                }
            }
            match hcp {
                6..=10 => bid(1, NT),
                11..=12 => bid(2, NT),
                _ => bid(3, NT),
            }
        }
        (_, os) => {
            if hcp >= 16 && os != NT && major(os) && len[os] >= 2 {
                bid(4, os)
            } else if hcp >= 16 && hand.flat() {
                bid(3, NT)
            } else {
                Some(Move::Pass)
            }
        }
    }
}

fn overcall(hand: &Hand, calls: &[(usize, Move)]) -> Option<Move> {
    let (_, top, _) = current(calls)?;
    let cheapest = |strain: usize| {
        let level = level_of(top) + u8::from(strain as u8 <= top % 5);
        value(level, strain)
    };
    let hcp = hand.hcp;
    if hand.balanced() && (15..=19).contains(&hcp) && level_of(cheapest(NT)) == 1 {
        return Some(Move::Bid(cheapest(NT)));
    }
    // Too strong for a suit overcall: double, and partner must bid.
    if hcp >= 17 {
        return Some(Move::Double);
    }
    let suit = (0..4)
        .filter(|&s| hand.len[s] >= 5)
        .max_by_key(|&s| (hand.len[s], s))?;
    let v = cheapest(suit);
    let ok = match level_of(v) {
        1 => (8..=16).contains(&hcp),
        2 => (11..=16).contains(&hcp),
        _ => false,
    };
    ok.then_some(Move::Bid(v))
}

fn advance(hand: &Hand, overcall: u8, calls: &[(usize, Move)]) -> Option<Move> {
    let (_, top, _) = current(calls)?;
    let cheapest = |strain: usize| {
        let level = level_of(top) + u8::from(strain as u8 <= top % 5);
        value(level, strain)
    };
    let os = strain_of(overcall);
    let hcp = hand.hcp;
    if os != NT && hand.len[os] >= 3 && hcp >= 6 {
        let v = cheapest(os);
        let wanted = match hcp {
            6..=10 => v,
            11..=14 => v + 5,
            _ if major(os) => value(4, os).max(v),
            _ => v + 5,
        };
        return (level_of(wanted) <= 4).then_some(Move::Bid(wanted));
    }
    None
}

/// The seat bids what the partnership can expect to make, judged from its
/// own hand and partner's picture; otherwise it competes or passes.
fn later(hand: &Hand, seat: usize, calls: &[(usize, Move)]) -> Move {
    let pictures = pictures(calls);
    let partner = (seat + 2) % 4;
    let p = &pictures[partner];
    let total = f32::from(hand.hcp) + p.estimate();
    let top = current(calls);
    let ours = top.is_some_and(|(owner, _, _)| owner % 2 == seat % 2);
    let fit = |s: usize| hand.len[s] + p.expected_len(s);
    let partner_balanced = (0..4).all(|s| p.len[s].0 >= 2);

    // The partnership's best strain.
    let major_fit = [SPADES, HEARTS]
        .into_iter()
        .filter(|&s| fit(s) >= 8)
        .max_by_key(|&s| (fit(s), s));
    let minor_fit = [DIAMONDS, CLUBS]
        .into_iter()
        .filter(|&s| fit(s) >= 8)
        .max_by_key(|&s| (fit(s), s));
    let notrump = hand.flat() || partner_balanced;
    let strain = match (major_fit, minor_fit) {
        (Some(m), _) => Some(m),
        (None, Some(_)) if notrump && (25.0..29.0).contains(&total) => Some(NT),
        (None, Some(m)) => Some(m),
        (None, None) if notrump => Some(NT),
        _ => None,
    };
    let target = strain.map(|s| {
        let level = if total >= 33.0 {
            6
        } else if s == NT {
            if total >= 25.0 { 3 } else { 0 }
        } else if major(s) && total >= 25.0 {
            4
        } else if !major(s) && total >= 29.0 {
            5
        } else {
            0
        };
        (level, s)
    });
    let cheapest = |strain: usize| {
        top.map_or(value(1, strain), |(_, t, _)| {
            value(level_of(t) + u8::from(strain as u8 <= t % 5), strain)
        })
    };
    let forcing = partner_forced(calls, seat);
    // Once the partnership is in game, only a slam is worth bidding on for.
    let in_game = top.is_some_and(|(owner, t, _)| {
        let (level, strain) = (level_of(t), strain_of(t));
        owner % 2 == seat % 2
            && (level >= 5 || (level == 4 && major(strain)) || (level >= 3 && strain == NT))
    });
    if in_game && target.is_none_or(|(level, _)| level < 6) {
        return Move::Pass;
    }
    // Without the values for game, answer partner's double in a suit.
    if answering_double(calls, seat) && target.is_none_or(|(level, _)| level == 0) {
        return describe(hand, seat, calls, &cheapest).unwrap_or(Move::Pass);
    }

    if let Some((level, s)) = target {
        if level > 0 {
            let v = value(level, s);
            if top.is_none_or(|(_, t, _)| v > t) {
                return Move::Bid(v);
            }
            if ours {
                return Move::Pass;
            }
        } else {
            // A part score: place it cheaply, or compete with a fit.
            let v = cheapest(s);
            let limit = if s == NT {
                if total >= 23.0 { 2 } else { 1 }
            } else {
                (fit(s).saturating_sub(6)).min(3)
            };
            let wrong_strain = top.is_some_and(|(_, t, _)| {
                let ts = strain_of(t);
                ts != s && (ts == NT || fit(ts) < 7)
            });
            if ours && !wrong_strain && !forcing {
                return Move::Pass;
            }
            if level_of(v) <= limit && (ours || total >= 19.0 || forcing) {
                return Move::Bid(v);
            }
        }
    }
    if !ours
        && let Some((_, t, false)) = top
        && penalty(hand.hcp, p, t)
    {
        return Move::Double;
    }
    if forcing {
        return describe(hand, seat, calls, &cheapest).unwrap_or(Move::Pass);
    }
    if strain.is_none() && !ours && total >= 20.0 {
        // No fit found yet: show a long suit cheaply.
        let long = hand.longest();
        let v = cheapest(long);
        if hand.len[long] >= 5 && level_of(v) <= 2 {
            return Move::Bid(v);
        }
    }
    if strain.is_none() && ours && total >= 23.0 {
        return describe(hand, seat, calls, &cheapest).unwrap_or(Move::Pass);
    }
    Move::Pass
}

/// Whether the opponents' contract is likely to fail by two or more.
fn penalty(hcp: u8, partner: &Picture, contract: u8) -> bool {
    let ours = f32::from(hcp) + f32::from(partner.hcp.0);
    let theirs = 40.0 - ours;
    let suit = strain_of(contract) != NT;
    let expected = 6.5 + (theirs - 20.0) / 3.0 + if suit { 0.5 } else { 0.0 };
    let needed = 6.0 + f32::from(level_of(contract));
    level_of(contract) >= 2 && needed - expected >= 2.0
}

/// Whether partner's last call was a double in place of an overcall, with the
/// opponents silent since: this seat must bid.
fn answering_double(calls: &[(usize, Move)], seat: usize) -> bool {
    let partner = (seat + 2) % 4;
    calls
        .iter()
        .rposition(|(who, m)| *who == partner && !matches!(m, Move::Pass))
        .is_some_and(|i| {
            calls[i].1 == Move::Double
                && situation(&calls[..i], partner) == Situation::Overcall
                && calls[i + 1..]
                    .iter()
                    .all(|(who, m)| who % 2 == seat % 2 || matches!(m, Move::Pass))
        })
}

/// Whether partner's last bid asks this seat to bid again.
fn partner_forced(calls: &[(usize, Move)], seat: usize) -> bool {
    let partner = (seat + 2) % 4;
    let opponents_bid_since = |i: usize| {
        calls[i + 1..]
            .iter()
            .any(|(who, m)| who % 2 != seat % 2 && !matches!(m, Move::Pass))
    };
    if answering_double(calls, seat) {
        return true;
    }
    let Some(i) = calls
        .iter()
        .rposition(|(who, m)| *who == partner && matches!(m, Move::Bid(_)))
    else {
        return false;
    };
    let Move::Bid(v) = calls[i].1 else {
        unreachable!()
    };
    // The opponents bidding since takes the obligation away.
    if opponents_bid_since(i) {
        return false;
    }
    match situation(&calls[..i], partner) {
        Situation::Response {
            opening,
            interfered: false,
        } => {
            let (ol, os) = (level_of(opening), strain_of(opening));
            let s = strain_of(v);
            match (ol, os) {
                (1, NT) => level_of(v) == 3 && s != NT,
                (2, NT) => level_of(v) == 3 && s != NT,
                (1, _) => s != os && s != NT,
                _ => false,
            }
        }
        _ => false,
    }
}

/// A natural descriptive bid: support, a new suit, a long suit or notrump.
fn describe(
    hand: &Hand,
    seat: usize,
    calls: &[(usize, Move)],
    cheapest: &dyn Fn(usize) -> u8,
) -> Option<Move> {
    let partner = (seat + 2) % 4;
    let partner_suits: Vec<usize> = (0..4).filter(|&s| bid_by(calls, partner, s)).collect();
    if let Some(&s) = partner_suits
        .iter()
        .filter(|&&s| hand.len[s] >= 3)
        .max_by_key(|&&s| hand.len[s])
    {
        return Some(Move::Bid(cheapest(s)));
    }
    let own = hand.longest();
    if bid_by(calls, seat, own) && hand.len[own] >= 6 {
        return Some(Move::Bid(cheapest(own)));
    }
    let top = current(calls).map_or(0, |(_, t, _)| level_of(t));
    let theirs = |s: usize| bid_by(calls, (seat + 1) % 4, s) || bid_by(calls, (seat + 3) % 4, s);
    if let Some(s) = (0..4)
        .rev()
        .filter(|&s| {
            hand.len[s] >= 4 && !bid_by(calls, seat, s) && !bid_by(calls, partner, s) && !theirs(s)
        })
        .filter(|&s| level_of(cheapest(s)) <= top.max(1))
        .max_by_key(|&s| (hand.len[s], s))
    {
        return Some(Move::Bid(cheapest(s)));
    }
    if hand.flat() {
        return Some(Move::Bid(cheapest(NT)));
    }
    if hand.len[own] >= 5 {
        return Some(Move::Bid(cheapest(own)));
    }
    Some(Move::Bid(cheapest(NT)))
}

/// Why the hint makes this call: the hand, then what the call tells partner.
fn reason(cards: &[Card], seat: usize, calls: &[(usize, Move)], call: Move) -> String {
    const NAMES: [&str; 4] = ["clubs", "diamonds", "hearts", "spades"];
    let hand = Hand::new(cards.iter().copied());
    let lengths: Vec<String> = (0..4)
        .rev()
        .map(|s| format!("{} {}", number(usize::from(hand.len[s])), NAMES[s]))
        .collect();
    let held = format!(
        "You have {} high-card points, with {}.",
        hand.hcp,
        list(&lengths)
    );
    let before = pictures(calls)[seat];
    let mut after = pictures(calls);
    read(calls, seat, call, &mut after);
    let after = after[seat];
    let mut shows = Vec::new();
    if after.hcp != before.hcp {
        shows.push(match after.hcp {
            (lo, 37) => format!("at least {lo} high-card points"),
            (0, hi) => format!("at most {hi} high-card points"),
            (lo, hi) if lo == hi => format!("exactly {lo} high-card points"),
            (lo, hi) => format!("{lo} to {hi} high-card points"),
        });
    }
    let balanced =
        (0..4).all(|s| after.len[s] == (2, 5)) && (0..4).any(|s| before.len[s] != (2, 5));
    if balanced {
        shows.push("a balanced hand".into());
    }
    for s in (0..4).rev() {
        if after.len[s] == before.len[s] || balanced {
            continue;
        }
        let words = |n: u8| number(usize::from(n));
        shows.push(match after.len[s] {
            (lo, 13) => format!("at least {} {}", words(lo), NAMES[s]),
            (0, hi) => format!("at most {} {}", words(hi), NAMES[s]),
            (lo, hi) if lo == hi => format!("exactly {} {}", words(lo), NAMES[s]),
            (lo, hi) => format!("{} to {} {}", words(lo), words(hi), NAMES[s]),
        });
    }
    let name = match call {
        Move::Bid(v) => super::bid_label(v),
        Move::Double => "Double".into(),
        Move::Redouble => "Redouble".into(),
        _ => "Pass".into(),
    };
    if shows.is_empty() {
        format!("{held} No other call fits your hand and the auction so far better.")
    } else {
        format!(
            "{held} {name} tells your partner you hold {}.",
            list(&shows)
        )
    }
}

impl Game {
    pub(super) fn bridge_bid(&self) -> Advice<Move> {
        let (hand, seat) = (&self.hands[self.turn], self.turn);
        let call = choose(hand, seat, &self.calls);
        Advice::new(call, reason(hand, seat, &self.calls, call))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::Suit;

    fn hand(spec: &str) -> Vec<Card> {
        // "AKQ2.KJ3.Q72.543" in spades, hearts, diamonds, clubs order.
        let suits = [Suit::Spades, Suit::Hearts, Suit::Diamonds, Suit::Clubs];
        let mut cards = Vec::new();
        for (part, suit) in spec.split('.').zip(suits) {
            for ch in part.chars() {
                let rank = match ch {
                    'A' => 1,
                    'K' => 13,
                    'Q' => 12,
                    'J' => 11,
                    'T' => 10,
                    d => d.to_digit(10).unwrap() as u8,
                };
                cards.push(Card {
                    id: suit as u32 * 13 + u32::from(rank),
                    suit,
                    rank,
                });
            }
        }
        assert_eq!(cards.len(), 13, "{spec}");
        cards
    }

    fn call(spec: &str, seat: usize, calls: &[(usize, Move)]) -> Move {
        choose(&hand(spec), seat, calls)
    }

    fn b(level: u8, strain: usize) -> Move {
        Move::Bid(value(level, strain))
    }

    #[test]
    fn openings() {
        assert_eq!(call("AK3.KJ3.Q72.A543", 0, &[]), b(1, NT));
        assert_eq!(call("AK543.KJ3.Q72.54", 0, &[]), b(1, SPADES));
        assert_eq!(call("AK54.KJ3.Q72.543", 0, &[]), b(1, CLUBS));
        assert_eq!(call("AK54.KJ3.Q732.54", 0, &[]), b(1, DIAMONDS));
        assert_eq!(call("KQJ954.53.Q72.54", 0, &[]), b(2, SPADES));
        assert_eq!(call("Q954.53.Q72.J543", 0, &[]), Move::Pass);
    }

    #[test]
    fn responses_raise_and_reach_game() {
        let opened = [(0, b(1, HEARTS)), (1, Move::Pass)];
        assert_eq!(call("Q54.K942.Q72.543", 2, &opened), b(2, HEARTS));
        assert_eq!(call("A54.K942.KQ2.543", 2, &opened), b(3, HEARTS));
        assert_eq!(call("A54.K942.KQ2.A43", 2, &opened), b(4, HEARTS));
        assert_eq!(call("AQ54.K9.Q72.5432", 2, &opened), b(1, SPADES));
        let nt = [(0, b(1, NT)), (1, Move::Pass)];
        assert_eq!(call("A54.K92.KQ2.5432", 2, &nt), b(3, NT));
        assert_eq!(call("54.K9.732.Q65432", 2, &nt), b(2, CLUBS));
        assert_eq!(call("54.K93.7432.Q654", 2, &nt), Move::Pass);
    }

    #[test]
    fn opener_places_the_contract_after_a_raise() {
        let calls = [
            (0, b(1, HEARTS)),
            (1, Move::Pass),
            (2, b(2, HEARTS)),
            (3, Move::Pass),
        ];
        // 18 points with partner's 6–9 make game; a minimum stays in the part score.
        assert_eq!(call("A5.AKQ54.KQ2.543", 0, &calls), b(4, HEARTS));
        assert_eq!(call("A5.KQ954.Q72.543", 0, &calls), Move::Pass);
    }

    #[test]
    fn opener_rebids_after_a_new_suit() {
        let calls = [
            (0, b(1, CLUBS)),
            (1, Move::Pass),
            (2, b(1, HEARTS)),
            (3, Move::Pass),
        ];
        // Four-card support raises; a balanced minimum rebids notrump.
        assert_eq!(call("A5.KJ54.Q72.K543", 0, &calls), b(2, HEARTS));
        assert_eq!(call("A54.J5.Q72.AK543", 0, &calls), b(1, NT));
    }

    #[test]
    fn pictures_follow_the_calls() {
        let calls = [
            (0, b(1, NT)),
            (1, Move::Pass),
            (2, b(2, NT)),
            (3, Move::Pass),
        ];
        let p = pictures(&calls);
        assert_eq!(p[0].hcp, (15, 17));
        assert_eq!(p[2].hcp, (8, 9));
        assert_eq!(p[1].hcp, (0, 37));
        let calls = [(0, Move::Pass), (1, b(1, SPADES))];
        let p = pictures(&calls);
        assert_eq!(p[0].hcp, (0, 11));
        assert_eq!(p[1].len[SPADES].0, 5);
    }

    #[test]
    fn overcalls_and_advances() {
        let calls = [(0, b(1, CLUBS))];
        assert_eq!(call("AQ954.K3.Q72.543", 1, &calls), b(1, SPADES));
        assert_eq!(call("AQ54.K3.Q72.5432", 1, &calls), Move::Pass);
        let calls = [(0, b(1, CLUBS)), (1, b(1, SPADES)), (2, Move::Pass)];
        assert_eq!(call("K54.Q93.J872.543", 3, &calls), b(2, SPADES));
    }

    #[test]
    fn strong_hands_double_and_partner_answers() {
        // 21 points, five hearts and two doubletons: too strong to overcall,
        // not balanced for notrump.
        let opened = [(0, b(1, CLUBS))];
        assert_eq!(call("AK54.AKJ54.K2.Q2", 1, &opened), Move::Double);
        let mut calls = opened.to_vec();
        calls.push((1, Move::Double));
        assert_eq!(pictures(&calls)[1].hcp, (17, 37));
        assert!(
            reason(&hand("AK54.AKJ54.K2.Q2"), 1, &opened, Move::Double)
                .contains("at least 17 high-card points")
        );
        // A weak partner still bids, and not in the opponents' suit.
        calls.push((2, Move::Pass));
        assert_eq!(call("J73.Q52.8643.J54", 3, &calls), b(1, DIAMONDS));
        assert!(answering_double(&calls, 3));
        // A bid by the opener's partner takes the obligation away.
        let mut contested = calls.clone();
        contested[2] = (2, b(1, DIAMONDS));
        assert!(!answering_double(&contested, 3));
    }
}
