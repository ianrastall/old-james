//! Built-in heads-up poker play. Each decision uses only what the acting seat
//! can see: its own cards, the board or the other player's face-up cards, the
//! number of cards the other player drew and the betting so far.
//!
//! The player samples the other hand's hidden cards and weights each sample by
//! how well it fits that player's checks, calls and raises on each street: a
//! hand's strength on a street is its chance against a random hand with the
//! cards known then. Playing out the rest of the deal for every sample gives
//! the chance of winning, and the bet, call or fold follows from that chance,
//! the price of continuing and a little deliberate variety.

use super::{Act, Game, Move, Variant};
use crate::Advice;
use crate::card::Card;
use rand::{Rng, SeedableRng, rngs::StdRng};

/// Hidden hands sampled for each decision.
const SAMPLES: usize = 300;
/// Random hands used to rate a sampled hand's strength on one street.
const RIVALS: usize = 40;
/// Omaha hands take longer to value, so it samples fewer.
const OMAHA_SAMPLES: usize = 160;
const OMAHA_RIVALS: usize = 20;
/// Ways the remaining cards fall for each sample.
const RUNOUTS: usize = 2;
/// Tries to find an original hand that the simple draw would replace the
/// number of cards the other player drew.
const DRAW_TRIES: usize = 400;

/// How the player bets. The defaults were chosen by benchmark.
#[derive(Clone, Copy, Debug)]
pub(super) struct Style {
    /// Weight the other player's hand by their betting.
    pub read: bool,
    /// Chance of winning needed to bet or raise before the last round.
    pub bet: f64,
    /// Chance of winning needed to bet or raise in the last round.
    pub last_bet: f64,
    /// Extra chance needed for each raise already made this round.
    pub reraise: f64,
    /// Extra chance needed to call for each betting round still to come.
    pub call_margin: f64,
    /// How often a weak hand bets in the last round when checked to.
    pub bluff: f64,
    /// How often a middling hand bets before the last round when checked to.
    pub semi_bluff: f64,
    /// How often a very strong hand checks before the last round.
    pub slowplay: f64,
    /// How strongly a raise implies a strong hand.
    pub raise_read: f64,
    /// Adjust the reads and bluffs to how the other player has bet.
    pub habits: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            read: true,
            bet: 0.56,
            last_bet: 0.6,
            reraise: 0.05,
            call_margin: 0.02,
            bluff: 0.15,
            semi_bluff: 0.2,
            slowplay: 0.15,
            raise_read: 1.5,
            habits: true,
        }
    }
}

impl Game {
    #[cfg(test)]
    pub fn advise(&self) -> Option<Move> {
        self.advice().map(|advice| advice.op)
    }

    /// The built-in choice for the seat to act, with the reason written for
    /// the person.
    pub fn advice(&self) -> Option<Advice<Move>> {
        if self.settled {
            return (!self.chips.contains(&0)).then(|| Advice::new(Move::Next, ""));
        }
        Some(self.reasoned(Style::default()))
    }

    #[cfg(test)]
    pub(super) fn decide(&self, style: Style) -> Move {
        self.reasoned(style).op
    }

    fn reasoned(&self, style: Style) -> Advice<Move> {
        let spot = Spot::new(self, style);
        let mut rng = StdRng::seed_from_u64(self.position_seed());
        let mut worlds = spot.worlds(&mut rng);
        if self.drawing {
            let (replace, wins, pat) = spot.best_draw(&mut worlds, &mut rng);
            let against = "against the hands Old James might hold, given the betting so far";
            let why = match replace.count_ones() {
                0 => format!(
                    "Keeping all five cards wins about {} of the time {against}. No replacement does better.",
                    percent(wins)
                ),
                n => format!(
                    "Replacing {} wins about {} of the time {against}; keeping all five wins about {}.",
                    if n == 1 {
                        "one card".to_string()
                    } else {
                        format!("{} cards", crate::words::number(n as usize))
                    },
                    percent(wins),
                    percent(pat)
                ),
            };
            return Advice::new(Move::Draw(replace), why);
        }
        let chance = spot.chance(&mut worlds, &mut rng);
        spot.bet(chance, &mut rng)
    }

    fn position_seed(&self) -> u64 {
        let mut hash = self.seed ^ 0x9e37_79b9_7f4a_7c15;
        for part in [
            u64::from(self.hand),
            self.log.len() as u64,
            self.turn as u64,
            self.street as u64,
            u64::from(self.drawing),
        ] {
            hash = (hash ^ part).wrapping_mul(0x0100_0000_01b3).rotate_left(29);
        }
        hash
    }
}

/// A card as 0 to 51: rank (deuce 0 to ace 12) plus 13 times the suit.
fn index(card: Card) -> u8 {
    (card.high() - 2) + 13 * card.suit as u8
}

fn mask(cards: &[u8]) -> u64 {
    cards.iter().fold(0, |m, &c| m | 1 << c)
}

/// Moves `count` random cards to the front of `cards`.
fn draw_front(cards: &mut [u8], count: usize, rng: &mut StdRng) {
    for i in 0..count.min(cards.len()) {
        let j = rng.random_range(i..cards.len());
        cards.swap(i, j);
    }
}

fn pack(category: u32, ranks: &[u8]) -> u32 {
    ranks
        .iter()
        .enumerate()
        .fold(category << 20, |value, (i, &r)| {
            value | u32::from(r) << (16 - 4 * i)
        })
}

/// The top of the highest straight in a set of ranks: 4 for five-high up to
/// 13 for ace-high.
fn straight(ranks: u16) -> Option<u8> {
    let ext = (u32::from(ranks) << 1) | (u32::from(ranks) >> 12 & 1);
    (4..=13u8)
        .rev()
        .find(|&top| (ext >> (top - 4)) & 0x1f == 0x1f)
}

/// The `count` highest ranks in a set.
fn highest(mut ranks: u16, count: usize) -> [u8; 5] {
    let mut out = [0; 5];
    for slot in out.iter_mut().take(count) {
        if ranks == 0 {
            break;
        }
        let rank = 15 - ranks.leading_zeros() as u8;
        *slot = rank;
        ranks &= !(1 << rank);
    }
    out
}

/// The value of the best five cards among five to seven; higher is better
/// and equal values tie, as at the showdown.
fn value(cards: &[u8]) -> u32 {
    let mut suits = [0u16; 4];
    let mut counts = [0u8; 13];
    for &c in cards {
        suits[usize::from(c / 13)] |= 1 << (c % 13);
        counts[usize::from(c % 13)] += 1;
    }
    let ranks = suits.iter().fold(0, |all, s| all | s);
    let flush = suits.iter().copied().find(|s| s.count_ones() >= 5);
    if let Some(high) = flush.and_then(straight) {
        return pack(8, &[high]);
    }
    let mut by = [[0u8; 7]; 5];
    let mut n = [0usize; 5];
    for rank in (0..13u8).rev() {
        let k = usize::from(counts[usize::from(rank)]);
        if k > 0 {
            by[k][n[k]] = rank;
            n[k] += 1;
        }
    }
    if n[4] > 0 {
        let quads = by[4][0];
        return pack(7, &[quads, highest(ranks & !(1 << quads), 1)[0]]);
    }
    if n[3] > 0 && (n[3] > 1 || n[2] > 0) {
        let pair = match (n[3] > 1, n[2] > 0) {
            (true, true) => by[3][1].max(by[2][0]),
            (true, false) => by[3][1],
            _ => by[2][0],
        };
        return pack(6, &[by[3][0], pair]);
    }
    if let Some(suit) = flush {
        return pack(5, &highest(suit, 5));
    }
    if let Some(high) = straight(ranks) {
        return pack(4, &[high]);
    }
    if n[3] > 0 {
        let trips = by[3][0];
        let kick = highest(ranks & !(1 << trips), 2);
        return pack(3, &[trips, kick[0], kick[1]]);
    }
    if n[2] >= 2 {
        let (a, b) = (by[2][0], by[2][1]);
        return pack(2, &[a, b, highest(ranks & !(1 << a) & !(1 << b), 1)[0]]);
    }
    if n[2] == 1 {
        let pair = by[2][0];
        let kick = highest(ranks & !(1 << pair), 3);
        return pack(1, &[pair, kick[0], kick[1], kick[2]]);
    }
    pack(0, &highest(ranks, 5))
}

/// Omaha uses exactly two private cards and three from the board.
fn omaha_value(hole: &[u8], board: &[u8]) -> u32 {
    let mut best = 0;
    for a in 0..hole.len() {
        for b in a + 1..hole.len() {
            for c in 0..board.len() {
                for d in c + 1..board.len() {
                    for e in d + 1..board.len() {
                        best = best.max(value(&[hole[a], hole[b], board[c], board[d], board[e]]));
                    }
                }
            }
        }
    }
    best
}

fn showdown(variant: Variant, own: &[u8], board: &[u8]) -> u32 {
    match variant {
        Variant::Omaha => omaha_value(own, board),
        Variant::Holdem => {
            let mut all = [0u8; 7];
            all[..own.len()].copy_from_slice(own);
            all[own.len()..own.len() + board.len()].copy_from_slice(board);
            value(&all[..own.len() + board.len()])
        }
        Variant::Draw | Variant::Stud => value(own),
    }
}

/// "62%", or "less than 1%" and "more than 99%" at the ends.
fn percent(share: f64) -> String {
    let value = share * 100.0;
    if value > 0.0 && value < 0.5 {
        "less than 1%".into()
    } else if (99.5..100.0).contains(&value) {
        "more than 99%".into()
    } else {
        format!("{value:.0}%")
    }
}

fn compare(a: u32, b: u32) -> f64 {
    match a.cmp(&b) {
        std::cmp::Ordering::Greater => 1.0,
        std::cmp::Ordering::Equal => 0.5,
        std::cmp::Ordering::Less => 0.0,
    }
}

/// The cards a simple draw replaces, by position: keep straights and better,
/// keep trips and pairs, draw one to four of a flush or an open straight, and
/// otherwise keep only the highest card.
pub(super) fn simple_draw(hand: &[u8]) -> u8 {
    let category = value(hand) >> 20;
    if category >= 4 {
        return 0;
    }
    let mut counts = [0u8; 13];
    for &c in hand {
        counts[usize::from(c % 13)] += 1;
    }
    let all = (1u8 << hand.len()) - 1;
    if category >= 1 {
        return (0..hand.len())
            .filter(|&i| counts[usize::from(hand[i] % 13)] == 1)
            .fold(0, |m, i| m | 1 << i);
    }
    for suit in 0..4 {
        let off: Vec<_> = (0..hand.len()).filter(|&i| hand[i] / 13 != suit).collect();
        if off.len() == 1 {
            return 1 << off[0];
        }
    }
    for i in 0..hand.len() {
        let rest = (0..hand.len())
            .filter(|&j| j != i)
            .fold(0u16, |m, j| m | 1 << (hand[j] % 13));
        let low = rest.trailing_zeros();
        // Four in a row, open at both ends: not ace-high and not ace-low.
        if rest >> low == 0b1111 && low + 3 < 12 {
            return 1 << i;
        }
    }
    let top = (0..hand.len()).max_by_key(|&i| hand[i] % 13).unwrap();
    all & !(1 << top)
}

/// Replaces the cards in `replace` from `fresh`, skipping any card in `skip`.
fn redraw(hand: &[u8], replace: u8, fresh: &[u8], skip: u64) -> [u8; 5] {
    let mut out = [0u8; 5];
    let mut supply = fresh.iter().copied().filter(|c| skip & 1 << c == 0);
    for (i, slot) in out.iter_mut().enumerate().take(hand.len()) {
        *slot = if replace & 1 << i != 0 {
            supply.next().unwrap()
        } else {
            hand[i]
        };
    }
    out
}

/// One possible arrangement of the cards the seat cannot see.
struct World {
    /// The other player's cards in hand order; before the draw, in Draw.
    theirs: Vec<u8>,
    /// The other player's cards after the draw, once they have drawn.
    drawn: Vec<u8>,
    /// Cards still to come, in any order.
    pool: Vec<u8>,
    weight: f64,
}

/// A random hand to measure a sampled hand against on one street.
struct Rival {
    /// Cards this rival uses, which a measured hand must not hold.
    used: u64,
    /// The complete board, for community games.
    board: Vec<u8>,
    value: u32,
    /// Cards to complete the measured hand, for Stud and Draw.
    stream: Vec<u8>,
}

struct Spot<'a> {
    game: &'a Game,
    style: Style,
    variant: Variant,
    seat: usize,
    mine: Vec<u8>,
    board: Vec<u8>,
    /// The other player's face-up cards, in Stud.
    shown: Vec<u8>,
    unseen: Vec<u8>,
    /// How many cards each seat replaced, once it has drawn.
    drew: [Option<usize>; 2],
    samples: usize,
    rivals: usize,
    /// How much the other player's raises and calls say about their hand,
    /// and how often a bluff is worth trying, from their habits.
    raise_read: f64,
    call_read: f64,
    bluffing: f64,
}

impl<'a> Spot<'a> {
    fn new(game: &'a Game, style: Style) -> Self {
        let seat = game.turn;
        let other = 1 - seat;
        let variant = game.rules.variant;
        let cards = |cards: &[Card]| cards.iter().map(|&c| index(c)).collect::<Vec<_>>();
        let mine = cards(&game.hands[seat]);
        let board = cards(&game.board);
        let shown = if variant == Variant::Stud {
            cards(super::stud_upcards(&game.hands[other]))
        } else {
            vec![]
        };
        let known = mask(&mine) | mask(&board) | mask(&shown) | mask(&cards(&game.discarded[seat]));
        let unseen = (0..52).filter(|c| known & 1 << c == 0).collect();
        let drew = std::array::from_fn(|s| {
            game.log.iter().find_map(|l| match l.act {
                Act::Draw(m) if l.seat == s => Some(m.count_ones() as usize),
                _ => None,
            })
        });
        let omaha = variant == Variant::Omaha;
        // Rates start from typical play and move toward what this player does.
        let habits = game.habits[other];
        let aggression = f64::from(habits.raises + 1) / f64::from(habits.chances + 4);
        let folding = f64::from(habits.folds + 1) / f64::from(habits.faced + 4);
        let (raise_read, call_read, bluffing) = if style.habits {
            (
                style.raise_read * ((0.65 - aggression) / 0.4).clamp(0.15, 1.25),
                (folding / 0.25).clamp(0.2, 1.5),
                (folding / 0.25).clamp(0.0, 1.5),
            )
        } else {
            (style.raise_read, 1.0, 1.0)
        };
        Self {
            game,
            style,
            variant,
            seat,
            mine,
            board,
            shown,
            unseen,
            drew,
            samples: if omaha { OMAHA_SAMPLES } else { SAMPLES },
            rivals: if omaha { OMAHA_RIVALS } else { RIVALS },
            raise_read,
            call_read,
            bluffing,
        }
    }

    fn other(&self) -> usize {
        1 - self.seat
    }

    fn worlds(&self, rng: &mut StdRng) -> Vec<World> {
        let mut worlds: Vec<_> = (0..self.samples).map(|_| self.sample(rng)).collect();
        if self.style.read {
            self.weigh(&mut worlds, rng);
        }
        worlds
    }

    fn sample(&self, rng: &mut StdRng) -> World {
        let mut deck = self.unseen.clone();
        let world = |theirs: Vec<u8>, drawn: Vec<u8>, pool: &[u8]| World {
            theirs,
            drawn,
            pool: pool.to_vec(),
            weight: 1.0,
        };
        match self.variant {
            Variant::Holdem | Variant::Omaha => {
                let n = self.variant.initial_cards();
                draw_front(&mut deck, n, rng);
                world(deck[..n].to_vec(), vec![], &deck[n..])
            }
            Variant::Stud => {
                let hidden = self.game.hands[self.other()].len() - self.shown.len();
                draw_front(&mut deck, hidden, rng);
                let mut theirs = deck[..2].to_vec();
                theirs.extend(&self.shown);
                theirs.extend(&deck[2..hidden]);
                world(theirs, vec![], &deck[hidden..])
            }
            Variant::Draw => {
                let Some(count) = self.drew[self.other()] else {
                    draw_front(&mut deck, 5, rng);
                    return world(deck[..5].to_vec(), vec![], &deck[5..]);
                };
                // An original hand that a simple draw would treat the same way.
                let mut replace = 0;
                for _ in 0..DRAW_TRIES {
                    draw_front(&mut deck, 5, rng);
                    replace = simple_draw(&deck[..5]);
                    if replace.count_ones() as usize == count {
                        break;
                    }
                }
                if replace.count_ones() as usize != count {
                    // Otherwise replace the lowest cards.
                    let mut order: Vec<usize> = (0..5).collect();
                    order.sort_by_key(|&i| deck[i] % 13);
                    replace = order[..count].iter().fold(0, |m, &i| m | 1 << i);
                }
                let theirs = deck[..5].to_vec();
                draw_front(&mut deck[5..], count, rng);
                let drawn = redraw(&theirs, replace, &deck[5..5 + count], 0).to_vec();
                world(theirs, drawn, &deck[5 + count..])
            }
        }
    }

    fn board_at(&self, street: usize) -> &[u8] {
        match self.variant {
            Variant::Holdem | Variant::Omaha => &self.board[..[0, 3, 4, 5][street]],
            _ => &[],
        }
    }

    /// The other player's cards as they stood on a street.
    fn held_at<'w>(&self, world: &'w World, street: usize) -> &'w [u8] {
        match self.variant {
            Variant::Stud => &world.theirs[..3 + street],
            Variant::Draw if street > 0 => &world.drawn,
            _ => &world.theirs,
        }
    }

    fn rival_set(&self, street: usize, rng: &mut StdRng) -> Vec<Rival> {
        let board = self.board_at(street);
        let known = mask(board);
        let mut deck: Vec<u8> = (0..52).filter(|c| known & 1 << c == 0).collect();
        (0..self.rivals)
            .map(|_| match self.variant {
                Variant::Holdem | Variant::Omaha => {
                    let need = 5 - board.len();
                    let n = self.variant.initial_cards();
                    draw_front(&mut deck, need + n, rng);
                    let mut full = board.to_vec();
                    full.extend(&deck[..need]);
                    let value = showdown(self.variant, &deck[need..need + n], &full);
                    Rival {
                        used: mask(&deck[..need + n]),
                        board: full,
                        value,
                        stream: vec![],
                    }
                }
                Variant::Stud => {
                    draw_front(&mut deck, 15, rng);
                    Rival {
                        used: mask(&deck[..7]),
                        board: vec![],
                        value: value(&deck[..7]),
                        stream: deck[7..15].to_vec(),
                    }
                }
                Variant::Draw => {
                    draw_front(&mut deck, 20, rng);
                    let hand = redraw(&deck[..5], simple_draw(&deck[..5]), &deck[5..10], 0);
                    Rival {
                        used: mask(&hand),
                        board: vec![],
                        value: value(&hand),
                        stream: deck[10..20].to_vec(),
                    }
                }
            })
            .collect()
    }

    /// A hand's chance against random hands, with the cards known on a street.
    fn strength(&self, held: &[u8], street: usize, rivals: &[Rival]) -> f64 {
        let held_mask = mask(held);
        let mut total = 0.0;
        let mut count = 0;
        for rival in rivals.iter().filter(|r| r.used & held_mask == 0) {
            let own = match self.variant {
                Variant::Holdem | Variant::Omaha => showdown(self.variant, held, &rival.board),
                Variant::Stud => {
                    let mut all = held.to_vec();
                    all.extend(
                        rival
                            .stream
                            .iter()
                            .filter(|&&c| held_mask & 1 << c == 0)
                            .take(7 - held.len()),
                    );
                    value(&all)
                }
                Variant::Draw if street == 0 => {
                    value(&redraw(held, simple_draw(held), &rival.stream, held_mask))
                }
                Variant::Draw => value(held),
            };
            total += compare(own, rival.value);
            count += 1;
        }
        if count == 0 {
            0.5
        } else {
            total / f64::from(count)
        }
    }

    /// Weights each world by how well the other player's hand fits their
    /// betting on each street.
    fn weigh(&self, worlds: &mut [World], rng: &mut StdRng) {
        let other = self.other();
        for street in 0..=self.game.street {
            let acts: Vec<Act> = self
                .game
                .log
                .iter()
                .filter(|l| {
                    l.seat == other
                        && l.street == street
                        && matches!(l.act, Act::Check | Act::Call | Act::Raise)
                })
                .map(|l| l.act)
                .collect();
            if acts.is_empty() {
                continue;
            }
            let rivals = self.rival_set(street, rng);
            let mut keyed: Vec<(f64, usize)> = worlds
                .iter()
                .enumerate()
                .map(|(i, w)| (self.strength(self.held_at(w, street), street, &rivals), i))
                .collect();
            keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
            let last = (keyed.len() - 1).max(1) as f64;
            let mut start = 0;
            while start < keyed.len() {
                let mut end = start;
                while end + 1 < keyed.len() && keyed[end + 1].0 == keyed[start].0 {
                    end += 1;
                }
                // Equal strengths share a percentile.
                let percentile = (start + end) as f64 / 2.0 / last;
                for &(_, i) in &keyed[start..=end] {
                    for act in &acts {
                        worlds[i].weight *= self.fit(*act, percentile);
                    }
                }
                start = end + 1;
            }
        }
    }

    fn fit(&self, act: Act, percentile: f64) -> f64 {
        match act {
            Act::Raise => (0.2 + percentile).powf(self.raise_read),
            Act::Call => (0.4 + percentile).powf(self.call_read),
            Act::Check => 1.2 - 0.4 * percentile,
            Act::BringIn | Act::Draw(_) => 1.0,
        }
    }

    fn i_drew(&self) -> bool {
        self.drew[self.seat].is_some()
    }

    /// Plays the rest of the deal once and scores it for the seat.
    fn outcome(&self, world: &mut World, rng: &mut StdRng) -> f64 {
        match self.variant {
            Variant::Holdem | Variant::Omaha => {
                let need = 5 - self.board.len();
                draw_front(&mut world.pool, need, rng);
                let mut board = self.board.clone();
                board.extend(&world.pool[..need]);
                compare(
                    showdown(self.variant, &self.mine, &board),
                    showdown(self.variant, &world.theirs, &board),
                )
            }
            Variant::Stud => {
                let mine = 7 - self.mine.len();
                let theirs = 7 - world.theirs.len();
                draw_front(&mut world.pool, mine + theirs, rng);
                let mut a = self.mine.clone();
                a.extend(&world.pool[..mine]);
                let mut b = world.theirs.clone();
                b.extend(&world.pool[mine..mine + theirs]);
                compare(value(&a), value(&b))
            }
            Variant::Draw => {
                draw_front(&mut world.pool, 10, rng);
                let mine = if self.i_drew() {
                    value(&self.mine)
                } else {
                    value(&redraw(
                        &self.mine,
                        simple_draw(&self.mine),
                        &world.pool[..5],
                        0,
                    ))
                };
                let theirs = if world.drawn.is_empty() {
                    value(&redraw(
                        &world.theirs,
                        simple_draw(&world.theirs),
                        &world.pool[5..10],
                        0,
                    ))
                } else {
                    value(&world.drawn)
                };
                compare(mine, theirs)
            }
        }
    }

    /// The weighted chance of winning at the showdown.
    fn chance(&self, worlds: &mut [World], rng: &mut StdRng) -> f64 {
        let mut total = 0.0;
        let mut weight = 0.0;
        for world in worlds.iter_mut() {
            let w = world.weight;
            let mut score = 0.0;
            for _ in 0..RUNOUTS {
                score += self.outcome(world, rng);
            }
            total += w * score / RUNOUTS as f64;
            weight += w;
        }
        if weight > 0.0 { total / weight } else { 0.5 }
    }

    /// The replacement that wins most often against the weighted hands, with
    /// its share of wins and the share for keeping every card.
    fn best_draw(&self, worlds: &mut [World], rng: &mut StdRng) -> (u8, f64, f64) {
        let mut scores = [0.0f64; 32];
        let mut weight = 0.0;
        for world in worlds.iter_mut() {
            weight += world.weight;
            draw_front(&mut world.pool, 10, rng);
            let theirs = if world.drawn.is_empty() {
                value(&redraw(
                    &world.theirs,
                    simple_draw(&world.theirs),
                    &world.pool[5..10],
                    0,
                ))
            } else {
                value(&world.drawn)
            };
            for (replace, score) in scores.iter_mut().enumerate() {
                let mine = value(&redraw(&self.mine, replace as u8, &world.pool[..5], 0));
                *score += world.weight * compare(mine, theirs);
            }
        }
        let mut best = 0;
        for replace in 1..32 {
            if scores[replace] > scores[best] + 1e-9 {
                best = replace;
            }
        }
        let share = |score: f64| if weight > 0.0 { score / weight } else { 0.5 };
        (best as u8, share(scores[best]), share(scores[0]))
    }

    fn bet(&self, chance: f64, rng: &mut StdRng) -> Advice<Move> {
        let game = self.game;
        let style = self.style;
        let owed = game.stake[self.other()].saturating_sub(game.stake[self.seat]);
        let can_raise = game.raise_to().is_some()
            && !(game.must_bring_in() && game.raise_to() <= Some(game.bring_in()));
        let raises = game
            .log
            .iter()
            .filter(|l| l.street == game.street && l.act == Act::Raise)
            .count() as f64;
        let left = (self.variant.last_street() - game.street) as f64;
        let roll: f64 = rng.random();
        let raise_at = if left == 0.0 {
            style.last_bet
        } else {
            style.bet
        } + style.reraise * raises;
        let odds = format!(
            "You win about {} of the time against the hands Old James might hold, given the betting so far.",
            percent(chance)
        );
        let word = if owed == 0 && !game.must_bring_in() {
            "bet"
        } else {
            "raise"
        };
        if can_raise && chance >= raise_at {
            let slowplay = owed == 0 && left > 0.0 && chance > 0.85 && roll < style.slowplay;
            return if slowplay {
                Advice::new(
                    Move::Match,
                    format!(
                        "{odds} With a hand this strong, checking now and then keeps Old James betting into it."
                    ),
                )
            } else {
                Advice::new(
                    Move::Raise,
                    format!(
                        "{odds} That is enough to {word}: {} is needed here.",
                        percent(raise_at)
                    ),
                )
            };
        }
        if owed == 0 || game.must_bring_in() {
            let bluff = if left == 0.0 {
                chance < 0.3 && roll < style.bluff * self.bluffing
            } else {
                chance >= 0.3 && roll < style.semi_bluff * self.bluffing
            };
            if can_raise && bluff && raises == 0.0 {
                let why = if left == 0.0 {
                    "This bet is a bluff: it wins the pot only if Old James folds. Bluffing now and then makes your bets harder to read."
                } else {
                    "Betting can win the pot at once if Old James folds, and the hand can still improve on later cards."
                };
                return Advice::new(Move::Raise, format!("{odds} {why}"));
            }
            let why = if game.must_bring_in() {
                format!(
                    "That is below the {} needed to complete the bet, so bring in for the minimum.",
                    percent(raise_at)
                )
            } else if can_raise {
                format!(
                    "That is below the {} needed to {word}, and checking costs nothing.",
                    percent(raise_at)
                )
            } else {
                "No more bets are allowed this round, and checking costs nothing.".to_string()
            };
            return Advice::new(Move::Match, format!("{odds} {why}"));
        }
        let need = f64::from(owed) / f64::from(game.pot + owed) + style.call_margin * left;
        let later = if style.call_margin > 0.0 && left > 0.0 {
            ", allowing for the betting still to come"
        } else {
            ""
        };
        let price = format!(
            "Calling {owed} makes the pot {}, so a call pays off if you win at least {} of the time{later}.",
            game.pot + owed,
            percent(need)
        );
        if chance >= need {
            Advice::new(Move::Match, format!("{odds} {price}"))
        } else {
            let short = if percent(chance) == percent(need) {
                " Your chance falls just short."
            } else {
                ""
            };
            Advice::new(
                Move::Fold,
                format!("{odds} {price}{short} Folding loses less in the long run."),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Rules, rank_five, rank_seven};
    use super::*;
    use crate::card::Suit;
    use std::time::Instant;

    fn rules(variant: Variant) -> Rules {
        Rules {
            variant,
            stack: 500,
            small_blind: 5,
            max_wagers: 4,
            ante: if variant == Variant::Stud { 1 } else { 0 },
        }
    }

    fn card(i: u8) -> Card {
        Card {
            id: u32::from(i) + 1,
            suit: Suit::ALL[usize::from(i / 13)],
            rank: if i % 13 == 12 { 1 } else { i % 13 + 2 },
        }
    }

    #[test]
    fn values_order_hands_as_the_showdown_does() {
        let mut rng = StdRng::seed_from_u64(3);
        let mut deck: Vec<u8> = (0..52).collect();
        for _ in 0..20_000 {
            draw_front(&mut deck, 14, &mut rng);
            let (a, b) = (&deck[..7], &deck[7..14]);
            let cards = |s: &[u8]| s.iter().map(|&i| card(i)).collect::<Vec<_>>();
            assert_eq!(index(card(a[0])), a[0]);
            assert_eq!(
                value(a).cmp(&value(b)),
                rank_seven(&cards(a)).cmp(&rank_seven(&cards(b))),
                "{a:?} {b:?}"
            );
            assert_eq!(
                value(&a[..5]).cmp(&value(&b[..5])),
                rank_five(&cards(&a[..5])).cmp(&rank_five(&cards(&b[..5])))
            );
        }
    }

    #[test]
    fn simple_draw_keeps_the_usual_cards() {
        // Ranks: deuce 0 to ace 12; suits add 13 each.
        let pair = [12, 12 + 13, 3, 21, 35];
        assert_eq!(simple_draw(&pair), 0b11100);
        let flush_draw = [0, 4, 7, 9, 13 + 11];
        assert_eq!(simple_draw(&flush_draw), 0b10000);
        let open = [3, 4 + 13, 5 + 26, 6, 11 + 39];
        assert_eq!(simple_draw(&open), 0b10000);
        let nothing = [0, 3 + 13, 6, 9 + 26, 12 + 39];
        assert_eq!(simple_draw(&nothing), 0b01111);
        let straight = [0, 1 + 13, 2, 3, 12 + 26];
        assert_eq!(simple_draw(&straight), 0);
    }

    type Player<'a> = &'a dyn Fn(&Game) -> Move;

    fn station(game: &Game) -> Move {
        if game.drawing {
            let mine: Vec<u8> = game.hands[game.turn].iter().map(|&c| index(c)).collect();
            Move::Draw(simple_draw(&mine))
        } else {
            Move::Match
        }
    }

    fn maniac(game: &Game) -> Move {
        if game.drawing {
            station(game)
        } else if game.choices().iter().any(|c| c.op == Move::Raise) {
            Move::Raise
        } else {
            Move::Match
        }
    }

    /// Chips seat 0 wins over a match of `hands` deals, with both stacks
    /// restored after each deal so the habits carry over but no one busts.
    fn play_match(rules: &Rules, seed: u64, hands: u64, players: [Player; 2]) -> (i64, u128) {
        let mut game = Game::new(rules.clone(), seed);
        let mut won = 0;
        let mut slowest = 0;
        for hand in 0..hands {
            while !game.settled {
                let start = Instant::now();
                let choice = players[game.turn](&game);
                slowest = slowest.max(start.elapsed().as_micros());
                assert!(
                    game.choices().iter().any(|c| c.op == choice),
                    "{choice:?} is not legal"
                );
                game.apply(choice);
            }
            won += i64::from(game.chips[0]) - i64::from(rules.stack);
            game.chips = [rules.stack; 2];
            if hand + 1 < hands {
                game.apply(Move::Next);
            }
        }
        (won, slowest)
    }

    /// Chips per hand that `a` wins from `b`, playing every deal from both seats.
    fn duel(variant: Variant, hands: u64, a: Player, b: Player) -> (f64, u128) {
        let rules = rules(variant);
        let (x, t1) = play_match(&rules, 7, hands, [a, b]);
        let (y, t2) = play_match(&rules, 7, hands, [b, a]);
        ((x - y) as f64 / (2 * hands) as f64, t1.max(t2))
    }

    fn built_in(game: &Game) -> Move {
        game.advise().unwrap()
    }

    #[test]
    fn built_in_play_is_legal_and_beats_simple_players() {
        for variant in [
            Variant::Holdem,
            Variant::Omaha,
            Variant::Draw,
            Variant::Stud,
        ] {
            let hands = if variant == Variant::Omaha { 15 } else { 30 };
            let (vs_station, _) = duel(variant, hands, &built_in, &station);
            let (vs_maniac, _) = duel(variant, hands, &built_in, &maniac);
            assert!(
                vs_station > 0.0,
                "{variant:?} against a calling player: {vs_station}"
            );
            assert!(
                vs_maniac > 0.0,
                "{variant:?} against a raising player: {vs_maniac}"
            );
        }
    }

    #[test]
    fn hints_use_only_what_the_seat_can_see() {
        for variant in [Variant::Holdem, Variant::Draw] {
            let rules = rules(variant);
            for seed in 0..10 {
                let mut a = Game::new(rules.clone(), seed);
                let mut b = Game::new(rules.clone(), seed);
                // Give each seat in `b` cards from the bottom of the stock, which
                // heads-up play never reaches, and check the other seat's advice.
                for seat in 0..2 {
                    let mut a = Game::new(rules.clone(), seed);
                    let mut b = Game::new(rules.clone(), seed);
                    let n = b.hands[seat].len();
                    b.hands[seat] = b.stock[..n].to_vec();
                    while !a.settled {
                        let advice = a.advise();
                        if a.turn != seat {
                            assert_eq!(advice, b.advise(), "{variant:?} seed {seed}");
                        }
                        let choice = advice.unwrap();
                        a.apply(choice);
                        b.apply(choice);
                    }
                }
                a.apply(Move::Match);
                b.apply(Move::Match);
            }
        }
    }

    #[test]
    #[ignore = "benchmark: cargo test --release poker_benchmarks -- --ignored --nocapture"]
    fn poker_benchmarks() {
        let honest = |game: &Game| {
            if game.settled {
                return Move::Next;
            }
            game.decide(Style {
                read: false,
                bluff: 0.0,
                semi_bluff: 0.0,
                slowplay: 0.0,
                ..Style::default()
            })
        };
        let unread = |game: &Game| {
            game.decide(Style {
                habits: false,
                ..Style::default()
            })
        };
        let hands = std::env::var("POKER_HANDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(200);
        for variant in [
            Variant::Holdem,
            Variant::Omaha,
            Variant::Draw,
            Variant::Stud,
        ] {
            for (name, other) in [
                ("calling", &station as Player),
                ("raising", &maniac as Player),
                ("honest", &honest as Player),
                ("without habits", &unread as Player),
            ] {
                let (edge, slowest) = duel(variant, hands, &built_in, other);
                println!("{variant:?} vs {name}: {edge:+.2} chips a hand, slowest {slowest} µs");
            }
        }
    }
}
