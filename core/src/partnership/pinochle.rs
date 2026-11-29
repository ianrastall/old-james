//! Built-in Pinochle play. Each decision uses only what the acting seat can
//! see: its own hand, the bidding, the meld every seat showed, the cards it
//! passed or received in the exchange, and the cards played this deal.
//!
//! Card play deals the unseen cards many times in ways that fit what the seat
//! has seen, plays each legal card out to the end of the deal and keeps the
//! card with the best average score. Bidding and naming trump deal the other
//! hands many times, make the exchange, count the meld and play each deal out.

use super::{Game, Move, Phase};
use crate::Advice;
use crate::card::{Card, Suit};
use rand::{Rng, SeedableRng, rngs::StdRng, seq::SliceRandom};

const KINDS: usize = 24;
const SAMPLES: usize = 80;
const BID_SAMPLES: usize = 40;
const NOISE: f64 = 0.1;
/// Points held back from the expected count when bidding. Over 200 games
/// against simple players, margins of 8, 4, 0 and -4 won 170, 181, 183 and
/// 185; beyond 4 the differences are within chance.
const MARGIN: f64 = 0.0;

type Counts = [u8; KINDS];

/// Rank order within a suit: 9, J, Q, K, 10, A.
fn order(rank: u8) -> usize {
    match rank {
        9 => 0,
        11 => 1,
        12 => 2,
        13 => 3,
        10 => 4,
        1 => 5,
        _ => unreachable!("not a Pinochle rank"),
    }
}

fn kind(card: Card) -> usize {
    card.suit as usize * 6 + order(card.rank)
}

fn suit_of(kind: usize) -> usize {
    kind / 6
}

fn level(kind: usize) -> usize {
    kind % 6
}

/// Aces, tens and kings count one each.
fn counter(kind: usize) -> i32 {
    i32::from(level(kind) >= 3)
}

fn counts(cards: &[Card]) -> Counts {
    let mut counts = [0; KINDS];
    for &card in cards {
        counts[kind(card)] += 1;
    }
    counts
}

/// Meld points for a hand given as counts; matches `meld_value`.
fn meld(hand: &Counts, trump: usize) -> i32 {
    let at = |suit: usize, level: usize| i32::from(hand[suit * 6 + level]);
    let runs = (1..6).map(|l| at(trump, l)).min().unwrap();
    let mut score = [0, 15, 150][runs as usize] + at(trump, 0);
    for suit in 0..4 {
        let marriages = at(suit, 2).min(at(suit, 3));
        score += if suit == trump {
            (marriages - runs) * 4
        } else {
            marriages * 2
        };
    }
    for (level, points) in [(5, 10), (3, 8), (2, 6), (1, 4)] {
        let around = (0..4).map(|s| at(s, level)).min().unwrap();
        score += [0, points, points * 10][around as usize];
    }
    let pinochles = at(Suit::Spades as usize, 2).min(at(Suit::Diamonds as usize, 1));
    score + [0, 4, 30][pinochles as usize]
}

/// What a card is worth to the maker beyond meld when trump is known.
fn play_value(kind: usize, trump: usize) -> f64 {
    if suit_of(kind) == trump {
        1.5 + 0.3 * level(kind) as f64
    } else {
        [0.0, 0.0, 0.0, 0.2, 0.4, 1.2][level(kind)]
    }
}

/// The four cards a partner sends the maker: trump and aces, keeping its own meld.
fn send_set(hand: &Counts, trump: usize) -> Counts {
    let mut left = *hand;
    let mut sent = [0; KINDS];
    for _ in 0..4 {
        let base = meld(&left, trump);
        let best = (0..KINDS)
            .filter(|&k| left[k] > 0)
            .max_by(|&a, &b| {
                let gift = |k: usize| {
                    let mut without = left;
                    without[k] -= 1;
                    let given = if suit_of(k) == trump {
                        4.0 + level(k) as f64
                    } else {
                        [0.0, 0.0, 0.0, 0.0, 1.0, 3.0][level(k)]
                    };
                    given - f64::from(base - meld(&without, trump))
                };
                // Ties keep the lower card.
                gift(a).total_cmp(&gift(b)).then(b.cmp(&a))
            })
            .unwrap();
        left[best] -= 1;
        sent[best] += 1;
    }
    sent
}

/// The four cards a maker returns: whatever adds least to its meld and play.
fn return_set(hand: &Counts, trump: usize) -> Counts {
    let value = |cards: &Counts| {
        f64::from(meld(cards, trump))
            + (0..KINDS)
                .map(|k| f64::from(cards[k]) * play_value(k, trump))
                .sum::<f64>()
    };
    let mut left = *hand;
    let mut returned = [0; KINDS];
    for _ in 0..4 {
        let best = (0..KINDS)
            .filter(|&k| left[k] > 0)
            .max_by(|&a, &b| {
                let keep = |k: usize| {
                    let mut without = left;
                    without[k] -= 1;
                    value(&without)
                };
                keep(a).total_cmp(&keep(b)).then(b.cmp(&a))
            })
            .unwrap();
        left[best] -= 1;
        returned[best] += 1;
    }
    returned
}

fn pick(counts: &Counts, in_hand: &[Card]) -> Card {
    *in_hand
        .iter()
        .find(|card| counts[kind(**card)] > 0)
        .expect("a chosen card in hand")
}

/// The rest of a deal with every hand known.
#[derive(Clone, Copy)]
struct Sim {
    hands: [Counts; 4],
    trick: [(usize, usize); 4],
    len: usize,
    turn: usize,
    trump: usize,
    tricks: [i32; 2],
    counters: [i32; 2],
    left: usize,
}

impl Sim {
    fn strength(&self, kind: usize, lead: usize) -> (u8, usize) {
        let suit = suit_of(kind);
        let class = if suit == self.trump {
            2
        } else {
            u8::from(suit == lead)
        };
        (class, level(kind))
    }

    /// The card winning the current trick; the first of equal cards wins.
    fn winner(&self) -> (usize, usize) {
        let lead = suit_of(self.trick[0].1);
        let mut best = self.trick[0];
        for &(seat, kind) in &self.trick[1..self.len] {
            if self.strength(kind, lead) > self.strength(best.1, lead) {
                best = (seat, kind);
            }
        }
        best
    }

    fn legal(&self) -> Vec<usize> {
        let hand = &self.hands[self.turn];
        let held = |suit: usize| (suit * 6..suit * 6 + 6).filter(|&k| hand[k] > 0);
        if self.len == 0 {
            return (0..KINDS).filter(|&k| hand[k] > 0).collect();
        }
        let lead = suit_of(self.trick[0].1);
        let mut candidates: Vec<usize> = held(lead).collect();
        if candidates.is_empty() {
            candidates = held(self.trump).collect();
        }
        if candidates.is_empty() {
            return (0..KINDS).filter(|&k| hand[k] > 0).collect();
        }
        let current = self.strength(self.winner().1, lead);
        let higher: Vec<usize> = candidates
            .iter()
            .copied()
            .filter(|&k| self.strength(k, lead) > current)
            .collect();
        if higher.is_empty() {
            candidates
        } else {
            higher
        }
    }

    fn play(&mut self, kind: usize) {
        let seat = self.turn;
        self.hands[seat][kind] -= 1;
        self.left -= 1;
        self.trick[self.len] = (seat, kind);
        self.len += 1;
        self.turn = (seat + 1) % 4;
        if self.len < 4 {
            return;
        }
        let winner = self.winner().0;
        self.tricks[winner % 2] += 1;
        self.counters[winner % 2] += self.trick.iter().map(|(_, k)| counter(*k)).sum::<i32>();
        self.len = 0;
        self.turn = winner;
        if self.left == 0 {
            self.counters[winner % 2] += 1;
        }
    }

    /// Whether no other hand holds a higher card of this card's suit.
    fn boss(&self, kind: usize) -> bool {
        let seat = self.turn;
        (kind + 1..suit_of(kind) * 6 + 6)
            .all(|k| (0..4).all(|s| s == seat || self.hands[s][k] == 0))
    }

    fn quick(&self, rng: &mut StdRng) -> usize {
        let legal = self.legal();
        if legal.len() > 1 && rng.random_bool(NOISE) {
            return legal[rng.random_range(0..legal.len())];
        }
        self.heuristic(&legal)
    }

    fn heuristic(&self, legal: &[usize]) -> usize {
        let seat = self.turn;
        let trump = self.trump;
        let low = |cards: &mut dyn Iterator<Item = usize>| {
            cards.min_by_key(|&k| (suit_of(k) == trump, counter(k), level(k)))
        };
        if self.len == 0 {
            // Cash a sure side-suit winner; otherwise lead low.
            if let Some(k) = legal
                .iter()
                .copied()
                .filter(|&k| suit_of(k) != trump && self.boss(k))
                .max_by_key(|&k| level(k))
            {
                return k;
            }
            return low(&mut legal.iter().copied()).unwrap();
        }
        let lead = suit_of(self.trick[0].1);
        let (winner, best) = self.winner();
        let current = self.strength(best, lead);
        let beats = legal.iter().any(|&k| self.strength(k, lead) > current);
        let last = self.len == 3;
        let partner_winning = winner % 2 == seat % 2;
        let smear = |cards: &[usize]| {
            cards
                .iter()
                .copied()
                .max_by_key(|&k| (counter(k), std::cmp::Reverse(level(k))))
                .unwrap()
        };
        if beats {
            if last {
                return smear(legal);
            }
            // The cheapest card that cannot be beaten, else the cheapest winner.
            let lead_trumped = suit_of(best) == trump && lead != trump;
            return legal
                .iter()
                .copied()
                .filter(|&k| self.boss(k) && !(lead_trumped && suit_of(k) != trump))
                .min_by_key(|&k| level(k))
                .unwrap_or_else(|| *legal.iter().min_by_key(|&&k| level(k)).unwrap());
        }
        if partner_winning && (last || self.boss(best)) {
            return smear(legal);
        }
        low(&mut legal.iter().copied()).unwrap()
    }

    fn rollout(mut self, rng: &mut StdRng) -> Self {
        while self.left > 0 {
            let kind = self.quick(rng);
            self.play(kind);
        }
        self
    }

    /// Deal points for each side, as `Game::score` counts them.
    fn points(&self, meld: [i32; 2], bid: i32, maker: usize) -> [i32; 2] {
        let earned = |side: usize| {
            if self.tricks[side] == 0 {
                0
            } else {
                self.counters[side] + meld[side]
            }
        };
        let mut points = [earned(0), earned(1)];
        if points[maker] < bid {
            points[maker] = -bid;
        }
        points
    }
}

impl Game {
    pub(super) fn advise_pinochle(&self) -> Option<Advice<Move>> {
        let seat = self.turn;
        let hand = &self.hands[seat];
        let mut rng = StdRng::seed_from_u64(
            self.seed
                ^ u64::from(self.deal) << 40
                ^ (self.history.len() as u64) << 24
                ^ (self.bid as u64) << 8
                ^ seat as u64,
        );
        Some(match self.phase {
            Phase::Bid => self.bid_choice(seat, &mut rng),
            Phase::Name => {
                let outlook = self.outlook(seat, &mut rng);
                let bid = self.bid;
                let suit = (0..4)
                    .max_by(|&a, &b| {
                        let value = |s: usize| {
                            outlook[s]
                                .iter()
                                .map(|&e| if e >= bid { e } else { -bid })
                                .sum::<i32>()
                        };
                        value(a).cmp(&value(b)).then(b.cmp(&a))
                    })
                    .unwrap();
                let made = outlook[suit].iter().filter(|&&e| e >= bid).count();
                Advice::new(
                    Move::Trump(Suit::ALL[suit]),
                    format!(
                        "With {} as trump, your side made the bid of {bid} in {made} of {BID_SAMPLES} sample deals played out to the end, the best result of any suit.",
                        Suit::ALL[suit].name()
                    ),
                )
            }
            Phase::Send | Phase::Return => {
                let trump = self.trump? as usize;
                let mut full = hand.clone();
                full.extend_from_slice(&self.exchange);
                let set = |cards: &Counts| {
                    if self.phase == Phase::Send {
                        send_set(cards, trump)
                    } else {
                        return_set(cards, trump)
                    }
                };
                let mut chosen = set(&counts(&full));
                // Cards already passed come from the same choice, unless the
                // person picked others; then choose afresh from what is left.
                let consistent = self.exchange.iter().all(|card| {
                    let count = &mut chosen[kind(*card)];
                    *count > 0 && {
                        *count -= 1;
                        true
                    }
                });
                if !consistent {
                    chosen = set(&counts(hand));
                }
                let why = if self.phase == Phase::Send {
                    "Your partner made the bid, so pass the cards that help most in play: trumps first, then aces, keeping cards that count toward your own meld."
                } else {
                    "Return the cards that add least to your meld and to your play."
                };
                Advice::new(Move::Card(pick(&chosen, hand).id), why)
            }
            Phase::Play => {
                let (card, why) = self.search(seat, &mut rng);
                Advice::new(Move::Card(card), why)
            }
            _ => return None,
        })
    }

    fn bid_choice(&self, seat: usize, rng: &mut StdRng) -> Advice<Move> {
        let partner = (seat + 2) % 4;
        // A partner already holding the contract is left to play it.
        if self.maker == Some(partner) {
            return Advice::new(
                Move::Pass,
                "Your partner holds the bid, so leave the contract to them.",
            );
        }
        let minimum = 25.max(self.bid + 1);
        let outlook = self.outlook(seat, rng);
        let (suit, expected) = outlook
            .iter()
            .map(|earned| earned.iter().sum::<i32>() as f64 / earned.len() as f64)
            .enumerate()
            .fold((0, f64::MIN), |best, (suit, value)| {
                if value > best.1 { (suit, value) } else { best }
            });
        let estimate = format!(
            "Played out over {BID_SAMPLES} sample deals with {} as trump, your side would take about {expected:.0} points, counting meld.",
            Suit::ALL[suit].name()
        );
        if f64::from(minimum) <= expected - MARGIN && minimum <= 60 {
            Advice::new(
                Move::Bid(minimum),
                format!("{estimate} That is enough to bid {minimum}."),
            )
        } else if minimum > 60 {
            Advice::new(
                Move::Pass,
                format!("{estimate} The built-in player does not bid above 60."),
            )
        } else {
            Advice::new(
                Move::Pass,
                format!("{estimate} That is not enough to bid {minimum}."),
            )
        }
    }

    /// For each trump suit, the maker side's earned points over sampled deals,
    /// with this seat as maker.
    fn outlook(&self, seat: usize, rng: &mut StdRng) -> [Vec<i32>; 4] {
        let own = counts(&self.hands[seat]);
        let mut unseen: Vec<usize> = (0..KINDS)
            .flat_map(|k| std::iter::repeat_n(k, usize::from(2 - own[k])))
            .collect();
        let mut results: [Vec<i32>; 4] = Default::default();
        for _ in 0..BID_SAMPLES {
            unseen.shuffle(rng);
            let mut hands = [[0u8; KINDS]; 4];
            hands[seat] = own;
            for (i, &k) in unseen.iter().enumerate() {
                hands[(seat + 1 + i / 12) % 4][k] += 1;
            }
            let rollout_seed: u64 = rng.random();
            for (trump, result) in results.iter_mut().enumerate() {
                let mut hands = hands;
                let partner = (seat + 2) % 4;
                let sent = send_set(&hands[partner], trump);
                for k in 0..KINDS {
                    hands[partner][k] -= sent[k];
                    hands[seat][k] += sent[k];
                }
                let returned = return_set(&hands[seat], trump);
                for k in 0..KINDS {
                    hands[seat][k] -= returned[k];
                    hands[partner][k] += returned[k];
                }
                let side = seat % 2;
                let meld_of = |s: usize| meld(&hands[s], trump) + meld(&hands[s + 2], trump);
                let melds = [meld_of(0), meld_of(1)];
                let sim = Sim {
                    hands,
                    trick: [(0, 0); 4],
                    len: 0,
                    turn: seat,
                    trump,
                    tricks: [0; 2],
                    counters: [0; 2],
                    left: 48,
                }
                .rollout(&mut StdRng::seed_from_u64(rollout_seed));
                result.push(if sim.tricks[side] == 0 {
                    0
                } else {
                    sim.counters[side] + melds[side]
                });
            }
        }
        results
    }

    /// Cards each other seat is known to hold: shown meld and the exchange.
    fn known(&self, seat: usize) -> [Counts; 4] {
        let mut known = [[0u8; KINDS]; 4];
        let maker = self.maker.unwrap();
        let partner = (maker + 2) % 4;
        for (other, known) in known.iter_mut().enumerate() {
            if other == seat {
                continue;
            }
            let shown = counts(&self.meld_cards[other]);
            let passed = if seat == maker && other == partner {
                counts(&self.returned)
            } else if seat == partner && other == maker {
                let back = counts(&self.returned);
                let mut sent = counts(&self.sent);
                for k in 0..KINDS {
                    sent[k] = sent[k].saturating_sub(back[k]);
                }
                sent
            } else {
                [0; KINDS]
            };
            for k in 0..KINDS {
                known[k] = shown[k].max(passed[k]);
            }
            for (player, card) in &self.history {
                if *player == other {
                    known[kind(*card)] = known[kind(*card)].saturating_sub(1);
                }
            }
        }
        known
    }

    /// The highest level each seat can still hold in each suit; -1 for a void.
    fn caps(&self) -> [[i8; 4]; 4] {
        let mut caps = [[5i8; 4]; 4];
        let trump = self.trump.unwrap() as usize;
        for trick in self.history.chunks(4) {
            let lead = suit_of(kind(trick[0].1));
            let strength = |k: usize| {
                let suit = suit_of(k);
                let class = if suit == trump {
                    2
                } else {
                    u8::from(suit == lead)
                };
                (class, level(k))
            };
            let mut best = kind(trick[0].1);
            for (seat, card) in &trick[1..] {
                let k = kind(*card);
                let suit = suit_of(k);
                let cap = &mut caps[*seat];
                if suit != lead {
                    cap[lead] = -1;
                    if suit != trump {
                        cap[trump] = -1;
                    }
                }
                if strength(k) <= strength(best) {
                    // A seat that could beat the winning card in the suit it played must.
                    if suit == suit_of(best) {
                        cap[suit] = cap[suit].min(level(best) as i8);
                    }
                } else {
                    best = k;
                }
            }
        }
        caps
    }

    fn sim(&self, seat: usize, rng: &mut StdRng) -> Sim {
        let trump = self.trump.unwrap() as usize;
        let known = self.known(seat);
        let caps = self.caps();
        let mut pool = [2u8; KINDS];
        let mut hands = known;
        hands[seat] = counts(&self.hands[seat]);
        for k in 0..KINDS {
            let used = hands.iter().map(|h| h[k]).sum::<u8>();
            pool[k] = pool[k].saturating_sub(used);
        }
        for (_, card) in &self.history {
            pool[kind(*card)] = pool[kind(*card)].saturating_sub(1);
        }
        let mut cards: Vec<usize> = (0..KINDS)
            .flat_map(|k| std::iter::repeat_n(k, usize::from(pool[k])))
            .collect();
        let need: [usize; 4] = std::array::from_fn(|s| {
            self.hands[s].len() - hands[s].iter().map(|&n| usize::from(n)).sum::<usize>()
        });
        let fits = |s: usize, k: usize, strict: bool| {
            s != seat && (!strict || level(k) as i8 <= caps[s][suit_of(k)])
        };
        let attempts = 30;
        'attempt: for attempt in 0..attempts {
            let strict = attempt + 1 < attempts;
            cards.shuffle(rng);
            cards.sort_by_key(|&k| (0..4).filter(|&s| fits(s, k, strict)).count());
            let mut dealt = hands;
            let mut room = need;
            for &k in &cards {
                if room.iter().all(|&r| r == 0) {
                    break;
                }
                let open: Vec<usize> = (0..4)
                    .filter(|&s| room[s] > 0 && fits(s, k, strict))
                    .collect();
                if open.is_empty() {
                    continue 'attempt;
                }
                let total: usize = open.iter().map(|&s| room[s]).sum();
                let mut at = rng.random_range(0..total);
                let s = *open
                    .iter()
                    .find(|&&s| {
                        if at < room[s] {
                            true
                        } else {
                            at -= room[s];
                            false
                        }
                    })
                    .unwrap();
                dealt[s][k] += 1;
                room[s] -= 1;
            }
            hands = dealt;
            break;
        }
        let mut trick = [(0, 0); 4];
        for (slot, (s, card)) in self.trick.iter().enumerate() {
            trick[slot] = (*s, kind(*card));
        }
        Sim {
            hands,
            trick,
            len: self.trick.len(),
            turn: seat,
            trump,
            tricks: self.tricks,
            counters: self.counters,
            left: self.hands.iter().map(Vec::len).sum(),
        }
    }

    fn search(&self, seat: usize, rng: &mut StdRng) -> (u32, String) {
        let hand = &self.hands[seat];
        let legal: Vec<Card> = self.legal(hand);
        let mut kinds: Vec<usize> = legal.iter().map(|c| kind(*c)).collect();
        kinds.sort_unstable();
        kinds.dedup();
        let card_of = |k: usize| legal.iter().find(|c| kind(**c) == k).unwrap().id;
        let name_of = |k: usize| legal.iter().find(|c| kind(**c) == k).unwrap().name();
        if kinds.len() == 1 {
            let why = if legal.len() == 1 {
                "It is your only legal card.".to_string()
            } else {
                format!(
                    "Both of your legal cards are the {}, so it makes no difference which you play.",
                    name_of(kinds[0])
                )
            };
            return (card_of(kinds[0]), why);
        }
        let maker = self.maker.unwrap() % 2;
        let side = seat % 2;
        let mut totals = vec![0i64; kinds.len()];
        for _ in 0..SAMPLES {
            let sim = self.sim(seat, rng);
            let rollout_seed: u64 = rng.random();
            for (total, &k) in totals.iter_mut().zip(&kinds) {
                let mut next = sim;
                next.play(k);
                // The same seed for every candidate keeps the comparison fair.
                let end = next.rollout(&mut StdRng::seed_from_u64(rollout_seed));
                let points = end.points(self.meld, self.bid, maker);
                *total += i64::from(points[side] - points[1 - side]);
            }
        }
        // Ties go to the lower card.
        let rank = |i: usize| (totals[i], std::cmp::Reverse(level(kinds[i])));
        let best = (0..kinds.len()).max_by_key(|&i| rank(i)).unwrap();
        let next = (0..kinds.len())
            .filter(|&i| i != best)
            .max_by_key(|&i| rank(i))
            .unwrap();
        let margin = (totals[best] - totals[next]) as f64 / SAMPLES as f64;
        let compared = if totals[best] == totals[next] {
            format!(
                "it does as well as the {} and keeps the higher card",
                name_of(kinds[next])
            )
        } else if margin < 0.5 {
            format!("it does slightly better than the {}", name_of(kinds[next]))
        } else {
            format!(
                "your side comes out about {margin:.0} points better than with the {}, the next best card",
                name_of(kinds[next])
            )
        };
        (
            card_of(kinds[best]),
            format!(
                "Each different card was played out to the end of the deal against {SAMPLES} guesses at the hidden hands; {compared}."
            ),
        )
    }

    #[cfg(test)]
    fn simple_play(&self, seat: usize, rng: &mut StdRng) -> u32 {
        let sim = self.sim(seat, rng);
        let k = sim.heuristic(&sim.legal());
        self.hands[seat].iter().find(|c| kind(**c) == k).unwrap().id
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Mode, Rules, SEATS, meld_value};
    use super::*;
    use Suit::{Clubs as C, Diamonds as D, Hearts as H, Spades as S};

    fn card(suit: Suit, rank: u8, copy: u32) -> Card {
        Card {
            id: copy * 52 + suit as u32 * 13 + u32::from(rank),
            suit,
            rank,
        }
    }

    fn game(seed: u64) -> Game {
        Game::new(
            Rules {
                mode: Mode::Pinochle,
                target: 150,
            },
            seed,
        )
    }

    #[test]
    fn meld_from_counts_matches_the_rules() {
        let mut rng = StdRng::seed_from_u64(1);
        for seed in 0..300 {
            let g = game(seed);
            let hand = &g.hands[rng.random_range(0..4)];
            for trump in Suit::ALL {
                assert_eq!(
                    meld(&counts(hand), trump as usize),
                    meld_value(hand, trump).0
                );
            }
        }
        let run = [1, 10, 13, 12, 11].map(|r| card(H, r, 0));
        assert_eq!(meld(&counts(&run), H as usize), 15);
        let pinochle = [card(S, 12, 0), card(D, 11, 0)];
        assert_eq!(meld(&counts(&pinochle), C as usize), 4);
    }

    #[test]
    fn partner_sends_trump_and_maker_returns_odd_cards() {
        let hand = [
            card(H, 1, 0),
            card(H, 10, 0),
            card(H, 9, 0),
            card(S, 1, 0),
            card(C, 9, 0),
            card(C, 11, 0),
            card(D, 9, 0),
            card(D, 12, 0),
            card(S, 9, 0),
            card(S, 11, 0),
            card(C, 12, 0),
            card(D, 11, 1),
        ];
        let sent = send_set(&counts(&hand), H as usize);
        for c in [card(H, 1, 0), card(H, 10, 0), card(H, 9, 0), card(S, 1, 0)] {
            assert_eq!(sent[kind(c)], 1, "should send {}", c.short());
        }
        let mut maker = vec![
            card(H, 1, 1),
            card(H, 10, 1),
            card(H, 13, 0),
            card(H, 12, 0),
            card(H, 11, 0),
            card(C, 1, 0),
            card(D, 1, 0),
            card(S, 1, 1),
            card(H, 1, 0),
            card(C, 9, 1),
            card(C, 11, 1),
            card(S, 9, 1),
        ];
        maker.extend([card(D, 9, 1), card(H, 9, 1), card(D, 10, 0), card(S, 12, 0)]);
        let back = return_set(&counts(&maker), H as usize);
        for c in [
            card(H, 1, 0),
            card(H, 10, 1),
            card(H, 13, 0),
            card(H, 12, 0),
            card(H, 11, 0),
        ] {
            assert_eq!(back[kind(c)], 0, "should keep {}", c.short());
        }
    }

    #[test]
    fn exchange_completes_one_card_at_a_time() {
        let mut g = game(5);
        while g.phase == Phase::Bid {
            g.apply(g.advise().unwrap());
        }
        g.apply(g.advise().unwrap());
        let partner = g.turn;
        let full = counts(&g.hands[partner]);
        let trump = g.trump.unwrap() as usize;
        let expected = send_set(&full, trump);
        let mut sent = [0u8; KINDS];
        for _ in 0..4 {
            let Some(Move::Card(id)) = g.advise() else {
                panic!("card expected");
            };
            let c = *g.hands[partner].iter().find(|c| c.id == id).unwrap();
            sent[kind(c)] += 1;
            g.apply(Move::Card(id));
        }
        assert_eq!(sent, expected);
        assert!(g.phase == Phase::Return);
    }

    #[test]
    fn hidden_deals_respect_known_cards_and_voids() {
        let mut g = game(3);
        let mut rng = StdRng::seed_from_u64(9);
        while g.phase != Phase::Play {
            g.apply(g.advise().unwrap());
        }
        for _ in 0..20 {
            g.apply(g.advise().unwrap());
        }
        let seat = g.turn;
        let known = g.known(seat);
        let caps = g.caps();
        for _ in 0..50 {
            let sim = g.sim(seat, &mut rng);
            for s in 0..4 {
                let held: usize = sim.hands[s].iter().map(|&n| usize::from(n)).sum();
                assert_eq!(held, g.hands[s].len());
                for k in 0..KINDS {
                    assert!(sim.hands[s][k] >= known[s][k]);
                    if s != seat && sim.hands[s][k] > 0 {
                        assert!(level(k) as i8 <= caps[s][suit_of(k)], "{} {k}", SEATS[s]);
                    }
                }
            }
            assert_eq!(sim.hands[seat], counts(&g.hands[seat]));
        }
        // The true hands satisfy every inferred limit.
        for (hand, caps) in g.hands.iter().zip(caps) {
            for c in hand {
                assert!(level(kind(*c)) as i8 <= caps[c.suit as usize]);
            }
        }
    }

    #[test]
    fn last_seat_smears_counters_to_a_winning_partner() {
        let mut g = game(1);
        g.phase = Phase::Play;
        g.trump = Some(H);
        g.maker = Some(0);
        g.bid = 25;
        g.hands = [
            vec![card(C, 13, 0), card(C, 9, 0), card(S, 9, 0)],
            vec![card(C, 10, 0), card(S, 10, 0)],
            vec![card(D, 1, 0), card(D, 10, 0)],
            vec![card(S, 1, 0), card(D, 12, 0)],
        ];
        g.trick = vec![(1, card(C, 1, 0)), (2, card(C, 11, 0)), (3, card(H, 9, 0))];
        g.history = g.trick.clone();
        g.turn = 0;
        // East trumped; South cannot win and keeps the king.
        let Some(Move::Card(id)) = g.advise() else {
            panic!()
        };
        assert_eq!(id, card(C, 9, 0).id);
    }

    /// Plays whole games: North–South use the advice, East–West `other`.
    fn match_score(games: u64, other: impl Fn(&Game, &mut StdRng) -> Move) -> (u32, i64) {
        let mut rng = StdRng::seed_from_u64(11);
        let (mut won, mut margin) = (0, 0);
        for seed in 0..games {
            let mut g = game(seed * 7919);
            for _ in 0..20_000 {
                if g.phase == Phase::Finished {
                    break;
                }
                let pick = if g.phase == Phase::Between {
                    Move::Next
                } else if g.turn.is_multiple_of(2) {
                    g.advise().unwrap()
                } else {
                    other(&g, &mut rng)
                };
                assert!(
                    g.choices().iter().any(|c| c.op == pick),
                    "{} chose an unavailable move {pick:?}",
                    SEATS[g.turn]
                );
                g.apply(pick);
            }
            assert!(g.phase == Phase::Finished, "game {seed} did not finish");
            won += u32::from(g.scores[0] > g.scores[1]);
            margin += i64::from(g.scores[0] - g.scores[1]);
        }
        (won, margin)
    }

    /// Bids on meld alone and plays by the rollout rules without searching.
    fn simple(g: &Game, rng: &mut StdRng) -> Move {
        let seat = g.turn;
        let hand = counts(&g.hands[seat]);
        match g.phase {
            Phase::Bid => {
                let best = (0..4).map(|t| meld(&hand, t)).max().unwrap();
                let minimum = 25.max(g.bid + 1);
                if g.maker != Some((seat + 2) % 4) && best + 15 >= minimum && minimum <= 60 {
                    Move::Bid(minimum)
                } else {
                    Move::Pass
                }
            }
            Phase::Name => {
                let suit = (0..4)
                    .max_by_key(|&t| {
                        meld(&hand, t)
                            + 2 * (t * 6..t * 6 + 6).map(|k| i32::from(hand[k])).sum::<i32>()
                    })
                    .unwrap();
                Move::Trump(Suit::ALL[suit])
            }
            Phase::Play => Move::Card(g.simple_play(seat, rng)),
            _ => g.advise().unwrap(),
        }
    }

    #[test]
    fn beats_a_simple_player() {
        let (won, margin) = match_score(12, simple);
        println!("won {won}/12, margin {margin}");
        assert!(won >= 5 && margin > 0);
    }

    #[test]
    #[ignore = "benchmark: cargo test --release pinochle_strength -- --ignored --nocapture"]
    fn pinochle_strength_against_a_simple_player() {
        let games = 200;
        let started = std::time::Instant::now();
        let (won, margin) = match_score(games, simple);
        println!(
            "won {won} of {games}, average margin {:.1}, in {:?}",
            margin as f64 / games as f64,
            started.elapsed()
        );
    }
}
