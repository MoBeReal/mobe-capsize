//! The solver: can a position be won, and with how few flips?
//!
//! Capsize is small enough to settle completely. The search tries the most promising
//! positions first and never looks at one twice; if it runs out of positions, there is no
//! way to win. So a deal's par (the fewest flips that win it) is exact, not an estimate.
//!
//! Cards that can go home do so at once, which never loses a win: see
//! `Capsize::auto_move`.

use crate::game::{Capsize, Deck, GMove, Level, COLS};
use std::collections::{BinaryHeap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

/// Positions to examine before giving up, for each number of flips. Deals take a few
/// hundred on average, and the hardest of thousands tried took about 23,000.
const BUDGET: usize = 1_000_000;

/// The most flips tried one at a time in practice, before searching without a limit.
const PRACTICE_FLIPS: u8 = 6;
/// As a number of flips: no limit.
const UNLIMITED: u8 = 255;

/// How a search ended.
pub enum Search {
    Win(Plan),
    /// Every position that can be reached was looked at: there is no win.
    NoWin,
    /// The search was stopped, or too big to finish.
    GaveUp,
}

/// A whole winning line, using as few flips as possible. Following one line is what makes
/// hint after hint lead to the win.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// Each step: the layout it starts from, and the move to make there.
    steps: Vec<(u64, GMove)>,
    flips: u32,
}

impl Plan {
    pub fn search(game: &Capsize) -> Search {
        Plan::search_until(game, &AtomicBool::new(false))
    }

    /// Look for a win with no flips, then with one, and so on, so the first one found
    /// needs the fewest. Stops early once `stop` is set.
    pub fn search_until(game: &Capsize, stop: &AtomicBool) -> Search {
        // In practice, up to six flips are tried in turn; then any number will do.
        let practice = game.practice();
        let most = if practice { PRACTICE_FLIPS } else { game.flips_left() };
        for flips in (0..=most).chain(practice.then_some(UNLIMITED)) {
            match search(game, flips, stop) {
                Found::Win(moves) => {
                    let mut g = game.clone();
                    g.auto_all();
                    let mut steps = Vec::with_capacity(moves.len());
                    for m in moves {
                        steps.push((g.layout_key(), m));
                        if g.apply(m).is_err() {
                            return Search::GaveUp; // can't happen: the search uses the same rules
                        }
                        g.auto_all();
                    }
                    let flips = steps.iter().filter(|(_, m)| matches!(m, GMove::Flip { .. })).count() as u32;
                    return Search::Win(Plan { steps, flips });
                }
                Found::Nothing => {}
                Found::GaveUp => return Search::GaveUp,
            }
        }
        Search::NoWin
    }

    /// The planned move for this position, if the game is still on the plan. A player who
    /// has turned automatic moves off may not have sent the free cards home yet: then the
    /// next one is the hint, since it leads back onto the plan.
    pub fn next(&self, game: &Capsize) -> Option<GMove> {
        let on_plan = |key: u64| self.steps.iter().find(|(k, _)| *k == key);
        if let Some((_, m)) = on_plan(game.layout_key()) {
            return Some(*m);
        }
        let m = game.auto_move()?;
        let mut tidied = game.clone();
        tidied.auto_all();
        (tidied.is_won() || on_plan(tidied.layout_key()).is_some()).then_some(m)
    }

    /// How many flips the whole line uses.
    pub fn flips(&self) -> u32 {
        self.flips
    }
}

/// The fewest flips that win this deal, or None if four aren't enough.
/// (Practice makes no difference to par.)
pub fn par(game: &Capsize) -> Option<u8> {
    let mut game = game.clone();
    game.set_practice(false);
    match Plan::search(&game) {
        Search::Win(plan) => Some(plan.flips() as u8),
        _ => None,
    }
}

/// Can this position be won, with the flips it has left (or without limit in practice)?
pub fn winnable(game: &Capsize) -> bool {
    matches!(Plan::search(game), Search::Win(_))
}

/// Starting from `first_seed`, find a deal of this level. Returns its number and par.
pub fn find_deal(deck: Deck, level: Level, first_seed: u64) -> (u64, Option<u8>) {
    let deal = |k: u64| {
        let seed = first_seed.wrapping_add(k * 7919) % 1_000_000_000;
        (seed, par(&Capsize::new(deck, seed)))
    };
    // About 1 short deal in 280 and 1 full deal in 1,600 needs all four flips.
    (0..60_000).map(deal).find(|(_, par)| level.accepts(*par)).unwrap_or_else(|| deal(0))
}

/// The daily challenge for a date like 20261211: the same deal everywhere, a Choppy one
/// (par 2) from the short deck.
pub fn daily_deal(date: u32) -> (u64, Option<u8>) {
    find_deal(Deck::Short, Level::Par(2), (date as u64).wrapping_mul(2_654_435_761) % 1_000_000_000)
}

// ---------------------------------------------------------------------------
// The search
// ---------------------------------------------------------------------------

enum Found {
    Win(Vec<GMove>),
    Nothing,
    GaveUp,
}

/// A position packed small, since the search keeps thousands. The columns' cards sit one
/// column after another in `cards`; a card is 16 x suit + rank.
#[derive(Clone, Copy)]
struct Packed {
    cards: [u8; 52],
    len: [u8; 10],
    home: [u8; 4],
    flips: u8,
}

/// `to` when a step turns column `from` over.
const TURN: u8 = 255;

#[derive(Clone, Copy)]
struct Node {
    pos: Packed,
    parent: u32,
    from: u8,
    to: u8,
    depth: u16,
}

fn card_fits(card: u8, below: u8) -> bool {
    card >> 4 == below >> 4 && card.abs_diff(below) == 1
}

impl Packed {
    fn new(game: &Capsize, flips: u8) -> Packed {
        let mut p = Packed { cards: [0; 52], len: [0; 10], home: game.home(), flips };
        let mut n = 0;
        for (i, col) in game.columns().iter().enumerate() {
            p.len[i] = col.len() as u8;
            for c in col {
                p.cards[n] = (c.suit.index() as u8) << 4 | c.rank;
                n += 1;
            }
        }
        p.settle();
        p
    }

    fn start(&self, col: usize) -> usize {
        self.len[..col].iter().map(|&n| n as usize).sum()
    }

    fn left(&self) -> usize {
        self.start(self.len.len())
    }

    fn pop(&mut self, col: usize) -> u8 {
        let (end, all) = (self.start(col + 1), self.left());
        let card = self.cards[end - 1];
        self.cards.copy_within(end..all, end - 1);
        self.len[col] -= 1;
        card
    }

    fn push(&mut self, col: usize, card: u8) {
        let (end, all) = (self.start(col + 1), self.left());
        self.cards.copy_within(end..all, end + 1);
        self.cards[end] = card;
        self.len[col] += 1;
    }

    /// The front card of every column (0 for an empty one).
    fn tops(&self) -> [u8; 10] {
        let mut end = 0;
        self.len.map(|n| {
            end += n as usize;
            if n == 0 {
                0
            } else {
                self.cards[end - 1]
            }
        })
    }

    /// Send home every card that can go.
    fn settle(&mut self) {
        while let Some(col) = self.tops().iter().position(|&c| c != 0 && self.home[(c >> 4) as usize] + 1 == c & 15) {
            let card = self.pop(col);
            self.home[(card >> 4) as usize] += 1;
        }
    }

    fn step(&self, from: u8, to: u8) -> Packed {
        let mut p = *self;
        if to == TURN {
            let start = p.start(from as usize);
            p.cards[start..start + p.len[from as usize] as usize].reverse();
            if p.flips != UNLIMITED {
                p.flips -= 1;
            }
        } else {
            let card = p.pop(from as usize);
            p.push(to as usize, card);
        }
        p.settle();
        p
    }

    /// The same for positions that differ only in the order of their columns.
    fn key(&self) -> u64 {
        let mut sum = 0u64;
        let mut at = 0;
        for &n in self.len.iter().filter(|&&n| n > 0) {
            let col = &self.cards[at..at + n as usize];
            at += n as usize;
            let h = col.iter().fold(0xcbf2_9ce4_8422_2325, |h: u64, &c| {
                let h = (h ^ c as u64).wrapping_mul(0x0000_0100_0000_01b3);
                h ^ h >> 29
            });
            sum = sum.wrapping_add(scramble(h));
        }
        sum ^ scramble(self.flips as u64 + 5555)
    }

    /// How far from won a position looks: cards left, and cards buried under higher ones.
    fn distance(&self, columns: usize) -> f32 {
        let mut d = -2.0 * self.flips as f32;
        let mut at = 0;
        for &n in &self.len[..columns] {
            if n == 0 {
                d -= 2.5;
            }
            let mut lowest = 99.0f32;
            for i in at..at + n as usize {
                let c = self.cards[i];
                let wait = ((c & 15) - self.home[(c >> 4) as usize]) as f32;
                d += 2.0;
                if lowest < wait {
                    d += 1.2 + 0.12 * (wait - lowest);
                }
                if i > at && card_fits(c, self.cards[i - 1]) {
                    d -= 0.35;
                }
                lowest = lowest.min(wait);
            }
            at += n as usize;
        }
        d
    }
}

fn scramble(mut z: u64) -> u64 {
    z = (z ^ z >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ z >> 31
}

/// A position waiting to be looked at; the heap gives the lowest score first.
struct Waiting(f32, u32);

impl PartialEq for Waiting {
    fn eq(&self, o: &Waiting) -> bool {
        self.cmp(o).is_eq()
    }
}
impl Eq for Waiting {}
impl PartialOrd for Waiting {
    fn partial_cmp(&self, o: &Waiting) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Waiting {
    fn cmp(&self, o: &Waiting) -> std::cmp::Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}

fn search(game: &Capsize, flips: u8, stop: &AtomicBool) -> Found {
    let columns = game.deck().columns();
    let first = Packed::new(game, flips);
    if first.left() == 0 {
        return Found::Win(Vec::new());
    }
    let mut nodes = vec![Node { pos: first, parent: 0, from: 0, to: 0, depth: 0 }];
    let mut seen = HashSet::from([first.key()]);
    let mut waiting = BinaryHeap::from([Waiting(0.0, 0)]);
    let mut work = 0;
    while let Some(Waiting(_, at)) = waiting.pop() {
        work += 1;
        if work > BUDGET || (work % 1024 == 0 && stop.load(Ordering::Relaxed)) {
            return Found::GaveUp;
        }
        let Node { pos, depth, .. } = nodes[at as usize];
        let tops = pos.tops();
        let empty = pos.len[..columns].iter().position(|&n| n == 0);
        for from in 0..columns {
            if pos.len[from] == 0 {
                continue;
            }
            // Onto a card that fits; to one empty column (they're all alike), unless the
            // card is already alone; or turn the column over.
            let onto = (0..columns).filter(|&to| to != from && tops[to] != 0 && card_fits(tops[from], tops[to]));
            let deep = pos.len[from] > 1;
            let steps =
                onto.chain(empty.filter(|_| deep)).map(|to| to as u8).chain((deep && pos.flips > 0).then_some(TURN));
            for to in steps {
                let next = pos.step(from as u8, to);
                if !seen.insert(next.key()) {
                    continue;
                }
                let id = nodes.len() as u32;
                nodes.push(Node { pos: next, parent: at, from: from as u8, to, depth: depth + 1 });
                if next.left() == 0 {
                    return Found::Win(trace(&nodes, id));
                }
                waiting.push(Waiting(next.distance(columns) + 0.12 * (depth + 1) as f32, id));
            }
        }
    }
    Found::Nothing
}

/// The moves that led to a position, from the start.
fn trace(nodes: &[Node], mut id: u32) -> Vec<GMove> {
    let mut moves = Vec::new();
    while id != 0 {
        let n = &nodes[id as usize];
        let before = &nodes[n.parent as usize].pos;
        let from = COLS + n.from as usize;
        moves.push(match n.to {
            TURN => GMove::Flip { pile: from },
            to => GMove::Cards { from, start: before.len[n.from as usize] as usize - 1, to: COLS + to as usize },
        });
        id = n.parent;
    }
    moves.reverse();
    moves
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::fits;
    use crate::Card;

    /// Follow the plan, as the app does with automatic moves on or off.
    fn play(deck: Deck, seed: u64, auto: bool) -> Option<Capsize> {
        let mut g = Capsize::new(deck, seed);
        if auto {
            g.auto_all();
        }
        let Search::Win(plan) = Plan::search(&g) else { return None };
        while !g.is_won() {
            let m = plan.next(&g).unwrap_or_else(|| panic!("{deck:?} #{seed} went off its own plan"));
            g.apply(m).unwrap();
            if auto {
                g.auto_all();
            }
        }
        assert_eq!(g.flips_used(), plan.flips());
        Some(g)
    }

    #[test]
    fn following_the_plan_wins_at_par() {
        for deck in Deck::ALL {
            let won = (0..150).filter(|&seed| play(deck, seed, true).is_some()).count();
            assert!(won >= 145, "{deck:?}: only {won} of 150");
            for seed in 0..40 {
                play(deck, seed, false);
            }
        }
    }

    /// The solver's answers against a plain search that uses only the public rules, never
    /// sends a card home for free, and tries every move.
    #[test]
    fn agrees_with_a_plain_search() {
        fn winnable(g: &Capsize) -> bool {
            let mut seen = HashSet::new();
            let mut todo = vec![g.clone()];
            while let Some(g) = todo.pop() {
                if g.is_won() {
                    return true;
                }
                let mut key: Vec<Vec<(usize, u8)>> =
                    g.columns().iter().map(|c| c.iter().map(|c| c.key()).collect()).collect();
                key.sort();
                key.push(vec![(9, g.flips_left())]);
                if seen.insert(key) {
                    todo.extend(g.legal_moves().into_iter().map(|m| {
                        let mut next = g.clone();
                        next.apply(m).unwrap();
                        next
                    }));
                }
            }
            false
        }
        // Smaller positions, so the plain search can finish: the aces and twos are home
        // already, and the other 28 cards are shuffled into the columns.
        let mut rng = crate::Rng::new(9);
        let (mut yes, mut no) = (0, 0);
        for i in 0..150 {
            let mut cards: Vec<String> = "SHDC".chars().flat_map(|s| (3..=9).map(move |r| format!("{r}{s}"))).collect();
            for i in (1..cards.len()).rev() {
                cards.swap(i, rng.below(i + 1));
            }
            let mut text = format!("deck=short\nmoves=0\nflips_left={}\n", i % 2);
            for s in "SHDC".chars() {
                text += &format!("pile=A{s} 2{s}\n");
            }
            for col in 0..7 {
                text += &format!("pile={}\n", cards.iter().skip(col).step_by(7).cloned().collect::<Vec<_>>().join(" "));
            }
            let g = Capsize::load_text(&text).unwrap();
            let expected = winnable(&g);
            assert_eq!(par(&g).is_some(), expected, "{text}");
            *(if expected { &mut yes } else { &mut no }) += 1;
        }
        assert!(yes >= 20 && no >= 20, "not a fair test: {yes} winnable, {no} not");
    }

    /// Unlimited flips rescue most deals that four can't win. (A few are jammed so tight
    /// that no number of flips helps.)
    #[test]
    fn practice_can_win_deals_that_four_flips_cannot() {
        let mut rescued = 0;
        for seed in 0..12_000 {
            let mut g = Capsize::new(Deck::Short, seed);
            if par(&g).is_some() {
                continue;
            }
            g.set_practice(true);
            g.auto_all();
            let Search::Win(plan) = Plan::search(&g) else { continue };
            assert!(plan.flips() > 4);
            while !g.is_won() {
                g.apply(plan.next(&g).expect("still on the plan")).unwrap();
                g.auto_all();
            }
            assert_eq!(g.flips_used(), plan.flips());
            rescued += 1;
        }
        assert!(rescued > 0);
    }

    #[test]
    fn finds_a_deal_at_every_level() {
        for level in Level::ALL {
            let (seed, p) = find_deal(Deck::Short, level, 1000);
            assert!(level.accepts(p));
            assert_eq!(par(&Capsize::new(Deck::Short, seed)), p);
        }
        assert_eq!(daily_deal(20261224), daily_deal(20261224));
        assert_eq!(daily_deal(20261224).1, Some(2));
    }

    #[test]
    fn a_card_is_the_same_in_both_forms() {
        for a in 1..=13 {
            for b in 1..=13 {
                let (x, y) = (Card::new(a, crate::Suit::Clubs, true), Card::new(b, crate::Suit::Clubs, true));
                assert_eq!(fits(&x, &y), card_fits(3 << 4 | a, 3 << 4 | b));
            }
        }
    }
}
