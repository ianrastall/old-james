//! Built-in Cribbage play for the other seat and for hints.
//!
//! Discards keep the four cards with the best expected hand, plus the crib's
//! expected value for the dealer or minus it for the nondealer. Pegging deals
//! the opponent's unseen cards many times, consistent with any Go they have
//! said, plays each candidate out to the end of the play with both seats
//! choosing their best, and keeps the card with the best average result.

use super::{Game, Move, Phase, hand_points, peg_points, value};
use crate::Advice;
use crate::card::{self, Card, Suit};
use crate::words::list;
use rand::{SeedableRng, rngs::StdRng, seq::SliceRandom};

const CRIB_SAMPLES: usize = 400;
const PEG_SAMPLES: usize = 150;
// Pegging out ends the game, which outweighs any count of points.
const WIN: i32 = 1000;

fn full_deck() -> Vec<Card> {
    let mut deck = card::deck(&Suit::ALL, 1, 0);
    deck.sort_by_key(|card| card.id);
    deck
}

fn id_mask(cards: &[Card]) -> u64 {
    cards.iter().fold(0, |mask, card| mask | 1 << card.id)
}

impl Game {
    #[cfg(test)]
    pub fn advise(&self) -> Option<Move> {
        self.advice().map(|advice| advice.op)
    }

    /// The built-in choice for the seat to act, with the reason written for
    /// the person.
    pub fn advice(&self) -> Option<Advice<Move>> {
        let seat = self.turn;
        match self.phase {
            Phase::Discard => Some(self.discard_choice(seat)),
            Phase::Peg => Some(self.peg_choice(seat)),
            Phase::Between | Phase::Finished => None,
        }
    }

    // The nondealer's discards always reach the crib first.
    fn own_crib(&self, seat: usize) -> &[Card] {
        if seat == 0 {
            &self.crib[..self.crib.len().min(2)]
        } else {
            self.crib.get(2..).unwrap_or(&[])
        }
    }

    fn discard_choice(&self, seat: usize) -> Advice<Move> {
        let hand = &self.hands[seat];
        let mine = self.own_crib(seat);
        let six: Vec<Card> = hand.iter().chain(mine).copied().collect();
        let dealer = seat == self.dealer;
        let (pair, kept, crib) = best_discard(&six, mine, dealer, self.seed);
        let card = *pair
            .iter()
            .find(|card| hand.contains(card))
            .expect("a discard from the hand");
        let keep: Vec<String> = six
            .iter()
            .filter(|c| !pair.contains(c))
            .map(|c| c.short())
            .collect();
        let owner = if dealer {
            "your own crib"
        } else {
            "Old James's crib"
        };
        let sign = if dealer { "plus" } else { "minus" };
        Advice::new(
            Move::Discard(card.id),
            format!(
                "Laying away the {} and the {} keeps {}, the best four cards on average: about {kept:.1} points with the starter, {sign} about {crib:.1} that the two discards add to {owner}.",
                pair[0].name(),
                pair[1].name(),
                list(&keep),
            ),
        )
    }

    fn peg_choice(&self, seat: usize) -> Advice<Move> {
        let other = 1 - seat;
        let hand = &self.hands[seat];
        let mut ranks: Vec<u8> = hand
            .iter()
            .filter(|card| self.count + value(**card) <= 31)
            .map(|card| card.rank)
            .collect();
        ranks.dedup();
        if ranks.is_empty() {
            return Advice::new(
                Move::Go,
                format!(
                    "The count is {}, and none of your cards fits without passing 31.",
                    self.count
                ),
            );
        }
        let card_of = |rank| {
            hand.iter()
                .find(|card| card.rank == rank)
                .expect("a card of that rank")
                .id
        };
        let now = |rank: u8| {
            let mut run: Vec<u8> = self.sequence.iter().map(|(_, c)| c.rank).collect();
            run.push(rank);
            peg_points(&run, self.count + rank.min(10))
        };
        let scores = |rank: u8| match now(rank) {
            0 => String::new(),
            1 => " It scores 1 now.".to_string(),
            n => format!(" It scores {n} now."),
        };
        if ranks.len() == 1 {
            let id = card_of(ranks[0]);
            let fits = hand
                .iter()
                .filter(|card| self.count + value(**card) <= 31)
                .count();
            let only = if fits == 1 {
                "It is your only card that keeps the count at 31 or less.".to_string()
            } else {
                format!(
                    "Every card that keeps the count at 31 or less is {}, so they play alike.",
                    crate::words::a(ranks[0])
                )
            };
            return Advice::new(Move::Play(id), format!("{only}{}", scores(ranks[0])));
        }
        let pool = self.unseen_for(seat);
        let held = self.hands[other].len();
        let mut base = Peg {
            count: self.count,
            last: self.sequence.last().map_or(other, |(s, _)| *s),
            go: self.go,
            turn: seat,
            need: self
                .scores
                .map(|score| i32::from(self.rules.target - score)),
            ..Peg::default()
        };
        for (slot, card) in hand.iter().enumerate() {
            base.hands[seat][slot] = card.rank;
        }
        for (_, card) in &self.sequence {
            base.run[base.len] = card.rank;
            base.len += 1;
        }
        let mut rng = StdRng::seed_from_u64(
            self.seed ^ self.deal << 40 ^ id_mask(hand).rotate_left(9) ^ u64::from(self.count),
        );
        let mut totals = vec![0i64; ranks.len()];
        let mut pool = pool;
        for _ in 0..PEG_SAMPLES {
            let (dealt, _) = pool.partial_shuffle(&mut rng, held);
            let mut state = base;
            for (slot, rank) in dealt.iter().enumerate() {
                state.hands[other][slot] = *rank;
            }
            for (total, &rank) in totals.iter_mut().zip(&ranks) {
                let mut next = state;
                next.play(rank);
                *total += i64::from(next.value(seat));
            }
        }
        // Ties go to the lower card, keeping higher cards for later counts.
        let best = (0..ranks.len())
            .max_by_key(|&i| (totals[i], std::cmp::Reverse(i)))
            .unwrap();
        let next = (0..ranks.len())
            .filter(|&i| i != best)
            .max_by_key(|&i| (totals[i], std::cmp::Reverse(i)))
            .unwrap();
        let margin = (totals[best] - totals[next]) as f64 / PEG_SAMPLES as f64;
        let id = card_of(ranks[best]);
        let other = hand.iter().find(|c| c.id == card_of(ranks[next])).unwrap();
        let compared = if margin >= f64::from(WIN) / 20.0 {
            format!(
                "it gives the best chance of reaching {} first",
                self.rules.target
            )
        } else if totals[best] == totals[next] {
            format!(
                "it does as well as the {} and keeps the higher card for later counts",
                other.name()
            )
        } else if margin < 0.05 {
            format!("it does slightly better than the {}", other.name())
        } else {
            format!(
                "it comes out about {margin:.1} points better than the {}, the next best card",
                other.name()
            )
        };
        let why = format!(
            "Each card that fits was played out to the end of the count against {PEG_SAMPLES} guesses at Old James's hand, with both of you choosing your best cards; {compared}.{}",
            scores(ranks[best])
        );
        Advice::new(Move::Play(id), why)
    }

    /// Ranks the opponent could still hold, as far as this seat can tell.
    fn unseen_for(&self, seat: usize) -> Vec<u8> {
        let other = 1 - seat;
        let mut known: Vec<Card> = self.kept[seat].clone();
        known.extend_from_slice(self.own_crib(seat));
        known.extend(self.starter);
        // Cards the opponent has already played are public.
        known.extend(
            self.kept[other]
                .iter()
                .filter(|card| !self.hands[other].contains(card)),
        );
        let known = id_mask(&known);
        let unseen: Vec<Card> = full_deck()
            .into_iter()
            .filter(|card| known & 1 << card.id == 0)
            .collect();
        let fits: Vec<u8> = unseen
            .iter()
            .filter(|card| value(**card) >= self.floor[other])
            .map(|card| card.rank)
            .collect();
        if fits.len() >= self.hands[other].len() {
            fits
        } else {
            unseen.iter().map(|card| card.rank).collect()
        }
    }
}

/// The best two cards to lay away from `six`, which must include `fixed`,
/// with the expected points of the hand plus or minus the crib.
fn best_discard(six: &[Card], fixed: &[Card], dealer: bool, seed: u64) -> ([Card; 2], f64, f64) {
    let held = id_mask(six);
    let unseen: Vec<Card> = full_deck()
        .into_iter()
        .filter(|card| held & 1 << card.id == 0)
        .collect();
    // The same starters and opposing discards for every choice keep the
    // comparison fair, and the same seed for both discards of a hand keeps
    // the second consistent with the first.
    let mut rng = StdRng::seed_from_u64(seed ^ held.rotate_left(17) ^ u64::from(dealer));
    let mut scratch = unseen.clone();
    let samples: Vec<[Card; 3]> = (0..CRIB_SAMPLES)
        .map(|_| {
            let (drawn, _) = scratch.partial_shuffle(&mut rng, 3);
            [drawn[0], drawn[1], drawn[2]]
        })
        .collect();
    let sign = if dealer { 1.0 } else { -1.0 };
    let mut best = ([six[0], six[1]], f64::MIN, 0.0, 0.0);
    for i in 0..six.len() {
        for j in i + 1..six.len() {
            let pair = [six[i], six[j]];
            if !fixed.iter().all(|card| pair.contains(card)) {
                continue;
            }
            let keep: Vec<Card> = six
                .iter()
                .copied()
                .filter(|card| !pair.contains(card))
                .collect();
            let hand = unseen
                .iter()
                .map(|&starter| f64::from(hand_points(&keep, starter, false)))
                .sum::<f64>()
                / unseen.len() as f64;
            let crib = samples
                .iter()
                .map(|[starter, a, b]| {
                    f64::from(hand_points(&[pair[0], pair[1], *a, *b], *starter, true))
                })
                .sum::<f64>()
                / samples.len() as f64;
            let total = hand + sign * crib;
            if total > best.1 + 1e-9 {
                best = (pair, total, hand, crib);
            }
        }
    }
    (best.0, best.2, best.3)
}

/// The play of one deal by rank alone, which is all pegging depends on.
#[derive(Clone, Copy, Default)]
struct Peg {
    hands: [[u8; 4]; 2],
    count: u8,
    run: [u8; 8],
    len: usize,
    last: usize,
    go: [bool; 2],
    turn: usize,
    points: [i32; 2],
    need: [i32; 2],
    over: bool,
    winner: Option<usize>,
}

impl Peg {
    fn empty(&self, seat: usize) -> bool {
        self.hands[seat].iter().all(|&rank| rank == 0)
    }

    fn award(&mut self, seat: usize, points: i32) {
        self.points[seat] += points;
        if self.points[seat] >= self.need[seat] {
            self.winner = Some(seat);
            self.over = true;
        }
    }

    fn play(&mut self, rank: u8) {
        let seat = self.turn;
        let slot = self.hands[seat]
            .iter()
            .position(|&r| r == rank)
            .expect("rank in hand");
        self.hands[seat][slot] = 0;
        self.count += rank.min(10);
        self.run[self.len] = rank;
        self.len += 1;
        self.last = seat;
        self.award(
            seat,
            i32::from(peg_points(&self.run[..self.len], self.count)),
        );
        if self.over {
            return;
        }
        if self.count == 31 {
            self.end_count(seat);
        } else if self.empty(0) && self.empty(1) {
            self.award(seat, 1);
            if !self.over {
                self.end_count(seat);
            }
        } else if !self.go[1 - seat] {
            self.turn = 1 - seat;
        }
    }

    fn go(&mut self) {
        let seat = self.turn;
        self.go[seat] = true;
        if self.go[1 - seat] {
            let last = self.last;
            self.award(last, 1);
            if !self.over {
                self.end_count(last);
            }
        } else {
            self.turn = 1 - seat;
        }
    }

    fn end_count(&mut self, last: usize) {
        self.count = 0;
        self.len = 0;
        self.go = [false; 2];
        if self.empty(0) && self.empty(1) {
            self.over = true;
        } else {
            self.turn = if self.empty(1 - last) { last } else { 1 - last };
        }
    }

    /// The result for `seat` with both seats playing their best from here.
    fn value(&self, seat: usize) -> i32 {
        if self.over {
            return match self.winner {
                Some(winner) if winner == seat => WIN,
                Some(_) => -WIN,
                None => self.points[seat] - self.points[1 - seat],
            };
        }
        let mut tried = [0u8; 4];
        let mut best = None::<i32>;
        for &rank in &self.hands[self.turn] {
            if rank == 0 || self.count + rank.min(10) > 31 || tried.contains(&rank) {
                continue;
            }
            tried[tried.iter().position(|&r| r == 0).unwrap()] = rank;
            let mut next = *self;
            next.play(rank);
            let result = next.value(seat);
            best = Some(match best {
                None => result,
                Some(b) if self.turn == seat => b.max(result),
                Some(b) => b.min(result),
            });
        }
        best.unwrap_or_else(|| {
            let mut next = *self;
            next.go();
            next.value(seat)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Rules;
    use super::*;

    fn c(rank: u8, suit: Suit) -> Card {
        Card {
            id: suit as u32 * 13 + u32::from(rank),
            rank,
            suit,
        }
    }

    fn pegging(hands: [Vec<Card>; 2], played: &[(usize, Card)], turn: usize) -> Game {
        let mut game = Game::new(Rules { target: 121 }, 0);
        game.phase = Phase::Peg;
        game.dealer = 1;
        game.turn = turn;
        game.starter = Some(c(13, Suit::Diamonds));
        game.kept = hands.clone();
        for (seat, card) in played {
            game.kept[*seat].push(*card);
            game.count += value(*card);
            game.sequence.push((*seat, *card));
        }
        game.hands = hands;
        game.crib.clear();
        game
    }

    #[test]
    fn keeps_the_five_and_tens_and_throws_a_pair_of_fives_to_its_own_crib() {
        use Suit::*;
        let six = [
            c(5, Clubs),
            c(5, Hearts),
            c(10, Spades),
            c(11, Diamonds),
            c(1, Clubs),
            c(9, Hearts),
        ];
        let (pair, ..) = best_discard(&six, &[], false, 1);
        assert!(
            pair.contains(&c(1, Clubs)) && pair.contains(&c(9, Hearts)),
            "{pair:?}"
        );
        // A nondealer gives no fives away; a dealer is glad of them.
        let six = [
            c(5, Clubs),
            c(5, Hearts),
            c(2, Spades),
            c(8, Diamonds),
            c(12, Clubs),
            c(13, Hearts),
        ];
        let (pair, ..) = best_discard(&six, &[], false, 1);
        assert!(
            !pair.contains(&c(5, Clubs)) && !pair.contains(&c(5, Hearts)),
            "{pair:?}"
        );
    }

    #[test]
    fn the_second_discard_completes_the_first_choice() {
        let mut game = Game::new(Rules { target: 121 }, 4);
        let first = game.advise().unwrap();
        game.apply(first);
        let second = game.advise().unwrap();
        let (Move::Discard(a), Move::Discard(b)) = (first, second) else {
            panic!("discards expected");
        };
        let six: Vec<Card> = game.hands[0].iter().chain(&game.crib).copied().collect();
        let (pair, ..) = best_discard(&six, &[], game.dealer == 0, game.seed);
        let mut ids = [pair[0].id, pair[1].id];
        ids.sort();
        let mut chosen = [a, b];
        chosen.sort();
        assert_eq!(ids, chosen);
    }

    #[test]
    fn takes_fifteen_and_thirty_one() {
        use Suit::*;
        let game = pegging(
            [
                vec![c(2, Clubs), c(5, Hearts), c(9, Spades)],
                vec![c(4, Clubs); 3],
            ],
            &[(1, c(10, Diamonds))],
            0,
        );
        assert_eq!(game.advise(), Some(Move::Play(c(5, Hearts).id)));
        let game = pegging(
            [
                vec![c(2, Clubs), c(8, Hearts), c(9, Spades)],
                vec![c(4, Clubs); 3],
            ],
            &[(1, c(10, Diamonds)), (0, c(12, Clubs)), (1, c(3, Hearts))],
            0,
        );
        assert_eq!(game.advise(), Some(Move::Play(c(8, Hearts).id)));
    }

    #[test]
    fn avoids_leading_a_five() {
        use Suit::*;
        let game = pegging(
            [
                vec![c(5, Clubs), c(3, Hearts), c(9, Spades), c(12, Spades)],
                vec![c(4, Clubs); 4],
            ],
            &[],
            0,
        );
        assert_ne!(game.advise(), Some(Move::Play(c(5, Clubs).id)));
    }

    #[test]
    fn hidden_hands_respect_a_go() {
        use Suit::*;
        let mut game = pegging(
            [
                vec![c(2, Clubs), c(3, Hearts)],
                vec![c(10, Clubs), c(12, Spades)],
            ],
            &[(0, c(10, Spades)), (1, c(9, Spades)), (0, c(8, Hearts))],
            1,
        );
        game.apply(Move::Go);
        assert!(game.unseen_for(0).iter().all(|&rank| rank >= 5));
    }

    #[test]
    fn exact_search_matches_the_rules() {
        // Replays both seats' best play through the real rules and checks
        // that the search's score for each seat matches what happens.
        for seed in 0..40 {
            let mut game = Game::new(Rules { target: 121 }, seed);
            while game.phase == Phase::Discard {
                game.apply(game.advise().unwrap());
            }
            let start = game.scores;
            let mut peg = Peg {
                turn: game.turn,
                need: [WIN; 2],
                ..Peg::default()
            };
            for seat in 0..2 {
                for (slot, card) in game.hands[seat].iter().enumerate() {
                    peg.hands[seat][slot] = card.rank;
                }
            }
            while game.phase == Phase::Peg {
                let choices = game.choices();
                let pick = choices
                    .iter()
                    .find(|choice| matches!(choice.op, Move::Go))
                    .map(|choice| choice.op)
                    .unwrap_or(choices[0].op);
                if let Move::Play(id) = pick {
                    let rank = full_deck()[id as usize - 1].rank;
                    peg.play(rank);
                } else {
                    peg.go();
                }
                game.apply(pick);
            }
            assert!(peg.over, "seed {seed}");
            let hands = |seat: usize| {
                i32::from(hand_points(&game.kept[seat], game.starter.unwrap(), false))
                    + if seat == game.dealer {
                        i32::from(hand_points(&game.crib, game.starter.unwrap(), true))
                    } else {
                        0
                    }
            };
            for (seat, before) in start.into_iter().enumerate() {
                if game.phase == Phase::Finished {
                    break;
                }
                assert_eq!(
                    i32::from(game.scores[seat] - before),
                    peg.points[seat] + hands(seat),
                    "seed {seed} seat {seat}"
                );
            }
        }
    }

    // ---- Benchmark ----

    fn simple(game: &Game) -> Move {
        let seat = game.turn;
        match game.phase {
            Phase::Discard => {
                // Best expected hand, ignoring the crib.
                let hand = &game.hands[seat];
                let mine = game.own_crib(seat);
                let six: Vec<Card> = hand.iter().chain(mine).copied().collect();
                let held = id_mask(&six);
                let unseen: Vec<Card> = full_deck()
                    .into_iter()
                    .filter(|card| held & 1 << card.id == 0)
                    .collect();
                let mut best = (hand[0], -1.0);
                for i in 0..six.len() {
                    for j in i + 1..six.len() {
                        let pair = [six[i], six[j]];
                        if !mine.iter().all(|card| pair.contains(card)) {
                            continue;
                        }
                        let keep: Vec<Card> = six
                            .iter()
                            .copied()
                            .filter(|card| !pair.contains(card))
                            .collect();
                        let total: f64 = unseen
                            .iter()
                            .map(|&s| f64::from(hand_points(&keep, s, false)))
                            .sum();
                        if total > best.1 {
                            let card = *pair.iter().find(|card| hand.contains(card)).unwrap();
                            best = (card, total);
                        }
                    }
                }
                Move::Discard(best.0.id)
            }
            Phase::Peg => {
                // Most points now; otherwise avoid leaving 5 or 21; then the highest card.
                let mut best = (Move::Go, (-1, 0, 0));
                for choice in game.choices() {
                    let Move::Play(id) = choice.op else { continue };
                    let card = *game.hands[seat].iter().find(|c| c.id == id).unwrap();
                    let count = game.count + value(card);
                    let mut ranks: Vec<u8> = game.sequence.iter().map(|(_, c)| c.rank).collect();
                    ranks.push(card.rank);
                    let key = (
                        i32::from(peg_points(&ranks, count)),
                        i32::from(!matches!(count, 5 | 21)),
                        i32::from(card.rank),
                    );
                    if key > best.1 {
                        best = (choice.op, key);
                    }
                }
                best.0
            }
            _ => Move::Next,
        }
    }

    fn matches(games: u64) -> u32 {
        let mut won = 0;
        for seed in 0..games {
            // Old James takes each seat in turn.
            let advised = (seed % 2) as usize;
            let mut game = Game::new(Rules { target: 121 }, seed * 7919);
            while game.phase != Phase::Finished {
                let action = if game.phase == Phase::Between {
                    Move::Next
                } else if game.turn == advised {
                    game.advise().unwrap()
                } else {
                    simple(&game)
                };
                game.apply(action);
            }
            won += u32::from(game.scores[advised] == 121);
        }
        won
    }

    #[test]
    fn beats_a_simple_player() {
        assert!(matches(20) >= 10);
    }

    #[test]
    #[ignore = "benchmark: cargo test --release strength -- --ignored --nocapture"]
    fn strength_against_a_simple_player() {
        let games = 400;
        let started = std::time::Instant::now();
        let won = matches(games);
        println!("won {won} of {games} in {:?}", started.elapsed());
    }
}
