//! The rules of Capsize, and how its table is laid out.
//!
//! Every card is dealt face up. Only the last card of a column can move: onto the next
//! card up or down in the same suit, or into an empty column. Four times per deal, a
//! whole column can be turned over, so that its buried end comes to the front.
//!
//! Piles: 0-3 are the foundations (spades, hearts, diamonds, clubs), then the columns.

use crate::{Card, Rng, Suit, SUITS};
use std::hash::{Hash, Hasher};

/// How many times a column can be turned over in one deal.
pub const FLIPS: u8 = 4;
/// The number of the first column's pile.
pub const COLS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Deck {
    /// Ace to 9 in seven columns.
    Short,
    /// The whole pack in ten columns.
    Full,
}

impl Deck {
    pub const ALL: [Deck; 2] = [Deck::Short, Deck::Full];

    pub fn name(self) -> &'static str {
        match self {
            Deck::Short => "Short deck",
            Deck::Full => "Full deck",
        }
    }

    /// Short name used in the save and statistics files.
    pub fn key(self) -> &'static str {
        match self {
            Deck::Short => "short",
            Deck::Full => "full",
        }
    }

    pub fn from_key(key: &str) -> Option<Deck> {
        Deck::ALL.into_iter().find(|d| d.key() == key)
    }

    pub fn ranks(self) -> u8 {
        match self {
            Deck::Short => 9,
            Deck::Full => 13,
        }
    }

    pub fn columns(self) -> usize {
        match self {
            Deck::Short => 7,
            Deck::Full => 10,
        }
    }
}

/// How hard a deal to look for: how many flips it needs (its par).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Any deal that can be won.
    Any,
    /// Deals that need exactly this many flips, 1 to 4.
    Par(u8),
}

impl Level {
    pub const ALL: [Level; 5] = [Level::Any, Level::Par(1), Level::Par(2), Level::Par(3), Level::Par(4)];

    pub fn name(self) -> &'static str {
        match self {
            Level::Any => "Any",
            Level::Par(1) => "Calm",
            Level::Par(2) => "Choppy",
            Level::Par(3) => "Rough",
            Level::Par(_) => "Storm",
        }
    }

    pub fn accepts(self, par: Option<u8>) -> bool {
        match self {
            Level::Any => par.is_some(),
            Level::Par(n) => par == Some(n),
        }
    }

    /// The number used in the settings file: 0 for any, or the par.
    pub fn number(self) -> u8 {
        match self {
            Level::Any => 0,
            Level::Par(n) => n,
        }
    }

    pub fn from_number(n: u8) -> Option<Level> {
        Level::ALL.into_iter().find(|l| l.number() == n)
    }
}

/// "1 flip", "3 flips".
pub fn flips_text(n: u32) -> String {
    format!("{} flip{}", n, if n == 1 { "" } else { "s" })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PileKind {
    Foundation,
    Tableau,
}

/// Where a pile sits, in card widths from the top-left of the table (a card is 1 x 1.4).
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub kind: PileKind,
    pub suit: Option<Suit>, // shown on an empty foundation
}

pub struct TableLayout {
    pub spots: Vec<Spot>,
    pub width: f32,        // in card widths, including margins
    pub height: f32,       // the minimum height needed, in card widths
    pub info: [f32; 4],    // x, y, width, height of the area for moves, par and time
    pub harbour: [f32; 4], // the same for the boats, one for each flip
}

/// A move: turn the column in pile `pile` over, or move the cards from `start` up in pile
/// `from` onto pile `to` (always the one card at the front of a column).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GMove {
    Flip { pile: usize },
    Cards { from: usize, start: usize, to: usize },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Capsize {
    deck: Deck,
    foundations: [Vec<Card>; 4],
    columns: Vec<Vec<Card>>, // the last card is the one that can move
    flips_left: u8,          // always all of them in practice
    flips_used: u32,
    practice: bool, // columns can be turned over without limit
    moves: u32,     // the player's moves and flips; cards going home aren't counted
}

/// Can `card` go on `below` in a column? The next card up or down in the same suit.
pub fn fits(card: &Card, below: &Card) -> bool {
    card.suit == below.suit && card.rank.abs_diff(below.rank) == 1
}

impl Capsize {
    pub fn empty(deck: Deck) -> Capsize {
        Capsize {
            deck,
            foundations: Default::default(),
            columns: vec![Vec::new(); deck.columns()],
            flips_left: FLIPS,
            flips_used: 0,
            practice: false,
            moves: 0,
        }
    }

    /// Deal game number `seed`. The same number always gives the same cards.
    pub fn new(deck: Deck, seed: u64) -> Capsize {
        let mut cards: Vec<Card> =
            SUITS.into_iter().flat_map(|s| (1..=deck.ranks()).map(move |r| Card::new(r, s, true))).collect();
        let mut rng = Rng::new(seed);
        for i in (1..cards.len()).rev() {
            cards.swap(i, rng.below(i + 1));
        }
        let mut g = Capsize::empty(deck);
        for (i, c) in cards.into_iter().enumerate() {
            g.columns[i % deck.columns()].push(c);
        }
        g
    }

    pub fn deck(&self) -> Deck {
        self.deck
    }

    pub fn columns(&self) -> &[Vec<Card>] {
        &self.columns
    }

    /// How many cards each foundation holds, in `SUITS` order.
    pub fn home(&self) -> [u8; 4] {
        [0, 1, 2, 3].map(|i| self.foundations[i].len() as u8)
    }

    pub fn flips_left(&self) -> u8 {
        self.flips_left
    }

    pub fn flips_used(&self) -> u32 {
        self.flips_used
    }

    /// Whether this is a practice game, with unlimited flips.
    pub fn practice(&self) -> bool {
        self.practice
    }

    /// Lift the limit on flips from here on, or bring it back (counting those already used).
    pub fn set_practice(&mut self, on: bool) {
        self.practice = on;
        self.flips_left = if on { FLIPS } else { (FLIPS as u32).saturating_sub(self.flips_used) as u8 };
    }

    pub fn moves(&self) -> u32 {
        self.moves
    }

    pub fn is_won(&self) -> bool {
        self.columns.iter().all(|c| c.is_empty())
    }

    pub fn piles(&self) -> Vec<&[Card]> {
        self.foundations.iter().chain(&self.columns).map(|p| p.as_slice()).collect()
    }

    fn pile(&self, i: usize) -> Option<&Vec<Card>> {
        if i < COLS {
            self.foundations.get(i)
        } else {
            self.columns.get(i - COLS)
        }
    }

    pub fn layout(&self) -> TableLayout {
        // Boats on the left, foundations on the right, moves and time in between.
        let n = self.deck.columns();
        let (gap, boats) = match self.deck {
            Deck::Short => (1.2, 2),
            Deck::Full => (1.12, 3),
        };
        let col = |i: usize| 0.2 + gap * i as f32;
        let mut spots: Vec<Spot> = SUITS
            .into_iter()
            .enumerate()
            .map(|(i, s)| Spot { x: col(n - 4 + i), y: 0.0, kind: PileKind::Foundation, suit: Some(s) })
            .collect();
        spots.extend((0..n).map(|i| Spot { x: col(i), y: 1.98, kind: PileKind::Tableau, suit: None }));
        let across = |from: usize, to: usize| col(to - 1) + 1.0 - col(from);
        TableLayout {
            spots,
            width: col(n - 1) + 1.2,
            height: 7.6,
            info: [col(boats), 0.0, across(boats, n - 4), 1.4],
            harbour: [col(0), 0.0, across(0, boats), 1.4],
        }
    }

    /// The same table for a phone held upright: the boats across the top, then moves and time
    /// beside the foundations, then the columns with the rest of the height to themselves.
    pub fn layout_tall(&self) -> TableLayout {
        let n = self.deck.columns();
        let (gap, sea) = match self.deck {
            Deck::Short => (1.08, 1.5),
            Deck::Full => (1.06, 2.1),
        };
        let col = |i: usize| 0.12 + gap * i as f32;
        let row = sea + 0.16;
        let mut spots: Vec<Spot> = SUITS
            .into_iter()
            .enumerate()
            .map(|(i, s)| Spot { x: col(n - 4 + i), y: row, kind: PileKind::Foundation, suit: Some(s) })
            .collect();
        spots.extend((0..n).map(|i| Spot { x: col(i), y: row + 2.46, kind: PileKind::Tableau, suit: None }));
        let across = |from: usize, to: usize| col(to - 1) + 1.0 - col(from);
        TableLayout {
            spots,
            width: col(n - 1) + 1.12,
            height: row + 6.4,
            info: [col(0), row, across(0, n - 4), 1.4],
            harbour: [col(0), 0.0, across(0, n), sea],
        }
    }

    /// The same table for a phone or tablet held sideways: the boats, moves and time, and the
    /// foundations two by two down the left side, and the columns beside them with all of the
    /// height. `height` is how much there is, and `title` how much of it to keep free at the
    /// top left, both in card widths.
    pub fn layout_wide(&self, height: f32, title: f32) -> TableLayout {
        let n = self.deck.columns();
        let gap = match self.deck {
            Deck::Short => 1.08,
            Deck::Full => 1.06,
        };
        let side = |i: usize| 0.12 + 1.08 * i as f32;
        let col = |i: usize| 2.5 + gap * i as f32;
        let height = height.max(title + 5.0);
        let home = height - 2.88; // two rows of foundations
        let sea = ((home - title) * 0.55).min(1.3);
        let mut spots: Vec<Spot> = SUITS
            .into_iter()
            .enumerate()
            .map(|(i, s)| Spot {
                x: side(i % 2),
                y: home + 1.48 * (i / 2) as f32,
                kind: PileKind::Foundation,
                suit: Some(s),
            })
            .collect();
        spots.extend((0..n).map(|i| Spot { x: col(i), y: 0.70, kind: PileKind::Tableau, suit: None }));
        TableLayout {
            spots,
            width: col(n - 1) + 1.12,
            height,
            info: [side(0), title + sea, 2.08, home - title - sea],
            harbour: [side(0), title, 2.08, sea],
        }
    }

    /// May the player pick up the cards from `start` to the top of `pile`?
    pub fn can_pick(&self, pile: usize, start: usize) -> bool {
        pile >= COLS && self.pile(pile).is_some_and(|p| start + 1 == p.len())
    }

    /// May the column in this pile be turned over now?
    pub fn can_flip(&self, pile: usize) -> bool {
        self.flips_left > 0 && pile >= COLS && self.pile(pile).is_some_and(|p| p.len() > 1)
    }

    fn goes_home(&self, c: &Card) -> bool {
        self.foundations[c.suit.index()].len() as u8 + 1 == c.rank
    }

    /// Make a move; a refused move leaves the game unchanged and says why.
    pub fn apply(&mut self, mv: GMove) -> Result<(), String> {
        match mv {
            GMove::Flip { pile } => {
                if self.flips_left == 0 {
                    return Err("No flips left: all four boats are over.".into());
                }
                if !self.can_flip(pile) {
                    return Err("Only a column with two or more cards can be turned over.".into());
                }
                self.columns[pile - COLS].reverse();
                if !self.practice {
                    self.flips_left -= 1;
                }
                self.flips_used += 1;
                self.moves += 1;
            }
            GMove::Cards { from, start, to } => {
                if from == to || to >= COLS + self.columns.len() {
                    return Err("Pick a different place.".into());
                }
                if !self.can_pick(from, start) {
                    return Err("Only the card at the front of a column can move.".into());
                }
                let card = self.columns[from - COLS][start];
                if to < COLS {
                    if !self.goes_home(&card) {
                        return Err(format!("The {} can't go on its foundation yet.", card.name()));
                    }
                    self.columns[from - COLS].pop();
                    self.foundations[card.suit.index()].push(card);
                } else {
                    if let Some(top) = self.columns[to - COLS].last() {
                        if !fits(&card, top) {
                            return Err(format!("The {} can't go on the {}.", card.name(), top.name()));
                        }
                    }
                    self.columns[from - COLS].pop();
                    self.columns[to - COLS].push(card);
                    self.moves += 1;
                }
            }
        }
        Ok(())
    }

    /// Every move the rules allow now.
    pub fn legal_moves(&self) -> Vec<GMove> {
        let mut out = Vec::new();
        for (c, col) in self.columns.iter().enumerate() {
            let Some(card) = col.last() else { continue };
            let (from, start) = (COLS + c, col.len() - 1);
            if self.goes_home(card) {
                out.push(GMove::Cards { from, start, to: card.suit.index() });
            }
            for (d, other) in self.columns.iter().enumerate() {
                if d != c && other.last().is_none_or(|top| fits(card, top)) {
                    out.push(GMove::Cards { from, start, to: COLS + d });
                }
            }
            if self.can_flip(from) {
                out.push(GMove::Flip { pile: from });
            }
        }
        out
    }

    /// Nothing can move at all, and the game isn't won.
    pub fn is_stuck(&self) -> bool {
        !self.is_won() && self.legal_moves().is_empty()
    }

    /// Where a click on this card should try to send it, best first: its foundation, the
    /// next card up (so the lower one is free to go home first), the next card down, and
    /// then an empty column.
    pub fn quick_targets(&self, pile: usize, start: usize) -> Vec<usize> {
        let Some(card) = self.pile(pile).and_then(|p| p.get(start)) else { return Vec::new() };
        let mut out = vec![card.suit.index()];
        for rank in [card.rank + 1, card.rank - 1] {
            out.extend(
                (0..self.columns.len())
                    .filter(|&c| self.columns[c].last().is_some_and(|t| t.suit == card.suit && t.rank == rank))
                    .map(|c| COLS + c),
            );
        }
        if start > 0 {
            out.extend(self.columns.iter().position(|c| c.is_empty()).map(|c| COLS + c));
        }
        out
    }

    /// One card that can go to its foundation now.
    ///
    /// This is always safe. Suppose a game can be won with the card still in a column.
    /// Then it can be won with the card already home, by making the same moves: anything
    /// that would have been put on the card is the next one up in its suit, and can go
    /// home itself instead. Columns only ever get shorter, so no move is lost.
    pub fn auto_move(&self) -> Option<GMove> {
        self.columns.iter().enumerate().find_map(|(c, col)| {
            let card = col.last().filter(|card| self.goes_home(card))?;
            Some(GMove::Cards { from: COLS + c, start: col.len() - 1, to: card.suit.index() })
        })
    }

    /// Send home every card that can go. Returns how many went.
    pub fn auto_all(&mut self) -> usize {
        let mut sent = 0;
        while let Some(m) = self.auto_move() {
            if self.apply(m).is_err() {
                break;
            }
            sent += 1;
        }
        sent
    }

    /// Identifies the exact position: every card in every pile, and the flips left.
    pub fn layout_key(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for pile in self.piles() {
            pile.len().hash(&mut h);
            for c in pile {
                c.key().hash(&mut h);
            }
        }
        (self.flips_left, self.practice).hash(&mut h);
        h.finish()
    }

    // ----- The guided game ----------------------------------------------------

    /// The guided first game: a nearly finished short deal that takes three moves, one of
    /// each kind.
    pub fn lesson() -> Capsize {
        let rank = |r: u8, suit: Suit| Card::new(r, suit, true);
        let (h, d) = (Suit::Hearts, Suit::Diamonds);
        let mut g = Capsize::empty(Deck::Short);
        for (suit, home) in SUITS.into_iter().zip([9, 3, 4, 9]) {
            g.foundations[suit.index()] = (1..=home).map(|r| rank(r, suit)).collect();
        }
        g.columns[1] = vec![rank(4, h), rank(5, h), rank(6, h)];
        g.columns[2] = vec![rank(6, d), rank(7, h)];
        g.columns[4] = vec![rank(5, d), rank(9, h)];
        g.columns[5] = vec![rank(8, h), rank(9, d), rank(8, d), rank(7, d)];
        g
    }

    /// The move the guided game asks for next.
    pub fn lesson_move(&self) -> Option<GMove> {
        let mv = match self.moves {
            0 => GMove::Cards { from: COLS + 2, start: 1, to: COLS + 1 },
            1 => GMove::Cards { from: COLS + 4, start: 1, to: COLS },
            2 => GMove::Flip { pile: COLS + 1 },
            _ => return None,
        };
        self.clone().apply(mv).ok().map(|_| mv)
    }

    /// In the guided game: does `after` come from the move it asked for? Any empty column
    /// will do for the second one.
    pub fn lesson_allows(&self, after: &Capsize) -> bool {
        let tidy = |g: &Capsize| {
            let mut g = g.clone();
            g.auto_all();
            g.columns.sort_by_key(|c| c.first().map(|c| c.key()));
            (g.columns, g.foundations, g.flips_used)
        };
        let Some(mv) = self.lesson_move() else { return true };
        let mut asked = self.clone();
        asked.apply(mv).is_ok() && tidy(&asked) == tidy(after)
    }

    // ----- Saving -------------------------------------------------------------

    pub fn save_text(&self) -> String {
        let mut out = format!(
            "deck={}\nmoves={}\nflips_left={}\nflips_used={}\npractice={}\n",
            self.deck.key(),
            self.moves,
            self.flips_left,
            self.flips_used,
            self.practice as u8
        );
        for p in self.piles() {
            let cards: Vec<String> = p.iter().map(encode_card).collect();
            out.push_str(&format!("pile={}\n", cards.join(" ")));
        }
        out
    }

    /// Read a saved game. None if anything is missing or the cards don't add up.
    pub fn load_text(text: &str) -> Option<Capsize> {
        let saved = Saved::parse(text)?;
        let deck = Deck::from_key(saved.get("deck")?)?;
        let mut g = Capsize::empty(deck);
        if saved.piles.len() != COLS + deck.columns() {
            return None;
        }
        let mut seen = std::collections::HashSet::new();
        if !saved.piles.iter().flatten().all(|c| c.rank <= deck.ranks() && seen.insert(c.key()))
            || seen.len() != 4 * deck.ranks() as usize
        {
            return None;
        }
        for (i, pile) in saved.piles.iter().enumerate() {
            if i < COLS {
                if !pile.iter().enumerate().all(|(n, c)| c.suit == SUITS[i] && c.rank as usize == n + 1) {
                    return None;
                }
                g.foundations[i] = pile.clone();
            } else {
                g.columns[i - COLS] = pile.clone();
            }
        }
        g.moves = saved.num("moves")?;
        g.flips_left = saved.num("flips_left").filter(|n| *n <= FLIPS)?;
        // Games saved by version 0.1 have neither of these lines.
        g.flips_used = saved.num("flips_used").unwrap_or((FLIPS - g.flips_left) as u32);
        g.practice = saved.num::<u8>("practice") == Some(1);
        Some(g)
    }
}

/// The move that led from one position to the next, whether or not cards then went home by
/// themselves. None if it wasn't a single move.
pub fn move_between(before: &Capsize, after: &Capsize) -> Option<GMove> {
    before.legal_moves().into_iter().find(|&m| {
        let mut g = before.clone();
        if g.apply(m).is_err() {
            return false;
        }
        let same = |g: &Capsize| g.layout_key() == after.layout_key();
        same(&g) || (g.auto_all() > 0 && same(&g))
    })
}

/// "AS", "10H", "QD": a card as text.
fn encode_card(c: &Card) -> String {
    format!("{}{}", c.rank_str(), c.suit.letter().to_ascii_uppercase())
}

fn decode_card(text: &str) -> Option<Card> {
    let suit = Suit::from_letter(text.chars().last()?.to_ascii_lowercase())?;
    let rank = match &text[..text.len() - 1] {
        "A" => 1,
        "J" => 11,
        "Q" => 12,
        "K" => 13,
        n => n.parse().ok().filter(|r| (2..=10).contains(r))?,
    };
    Some(Card::new(rank, suit, true))
}

/// A saved game: "key=value" lines plus "pile=..." lines in order.
pub struct Saved {
    fields: Vec<(String, String)>,
    piles: Vec<Vec<Card>>,
}

impl Saved {
    pub fn parse(text: &str) -> Option<Saved> {
        let mut saved = Saved { fields: Vec::new(), piles: Vec::new() };
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            if k.trim() == "pile" {
                saved.piles.push(v.split_whitespace().map(decode_card).collect::<Option<_>>()?);
            } else {
                saved.fields.push((k.trim().to_string(), v.trim().to_string()));
            }
        }
        Some(saved)
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    pub fn num<T: std::str::FromStr>(&self, key: &str) -> Option<T> {
        self.get(key)?.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cards(text: &str) -> Vec<Card> {
        text.split_whitespace().map(|t| decode_card(t).unwrap()).collect()
    }

    #[test]
    fn the_touch_tables_fit_and_nothing_overlaps() {
        for deck in Deck::ALL {
            let game = Capsize::new(deck, 1);
            // (The wide one as on a phone, on a tablet, and with hardly any room.)
            for t in [
                game.layout_tall(),
                game.layout_wide(6.4, 1.0),
                game.layout_wide(8.6, 1.35),
                game.layout_wide(0.0, 0.5),
            ] {
                assert_eq!(t.spots.len(), COLS + deck.columns());
                let mut areas: Vec<[f32; 4]> = t.spots.iter().map(|s| [s.x, s.y, 1.0, 1.4]).collect();
                areas.extend([t.info, t.harbour]);
                for (i, a) in areas.iter().enumerate() {
                    assert!(a[0] >= 0.0 && a[0] + a[2] <= t.width && a[1] + a[3] <= t.height + 0.001);
                    for b in &areas[i + 1..] {
                        let apart =
                            a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1];
                        assert!(apart, "{a:?} and {b:?} overlap");
                    }
                }
            }
        }
    }

    #[test]
    fn deals_are_complete() {
        for deck in Deck::ALL {
            let g = Capsize::new(deck, 77);
            assert_eq!(g.columns.iter().map(|c| c.len()).sum::<usize>(), 4 * deck.ranks() as usize);
            assert_eq!(g.layout().spots.len(), g.piles().len());
            assert_eq!(Capsize::load_text(&g.save_text()), Some(g));
        }
    }

    #[test]
    fn every_number_is_a_different_deal() {
        let deals: std::collections::HashSet<u64> =
            (0..2000).map(|n| Capsize::new(Deck::Short, n).layout_key()).collect();
        assert_eq!(deals.len(), 2000);
    }

    #[test]
    fn damaged_saves_are_refused() {
        let text = Capsize::new(Deck::Short, 5).save_text();
        assert!(Capsize::load_text(&text.replace("AS", "2S")).is_none(), "a card twice");
        assert!(Capsize::load_text(&text.replace("flips_left=4", "flips_left=9")).is_none());
        assert!(Capsize::load_text("deck=short\nmoves=0\n").is_none());
    }

    #[test]
    fn columns_build_up_or_down_in_suit() {
        let mut g = Capsize::empty(Deck::Short);
        g.columns[0] = cards("9S 6H");
        g.columns[1] = cards("7H");
        g.columns[2] = cards("5H");
        g.columns[3] = cards("7D");
        assert!(g.clone().apply(GMove::Cards { from: 4, start: 1, to: 5 }).is_ok());
        assert!(g.clone().apply(GMove::Cards { from: 4, start: 1, to: 6 }).is_ok());
        assert!(g.clone().apply(GMove::Cards { from: 4, start: 1, to: 7 }).is_err(), "another suit");
        assert!(g.clone().apply(GMove::Cards { from: 4, start: 1, to: 8 }).is_ok(), "an empty column");
        assert!(g.clone().apply(GMove::Cards { from: 4, start: 0, to: 8 }).is_err(), "a buried card");
        assert_eq!(g.quick_targets(4, 1), vec![1, 5, 6, 8]);
    }

    #[test]
    fn four_flips_and_no_more() {
        let mut g = Capsize::empty(Deck::Short);
        g.columns[0] = cards("2S 9H 5D");
        g.columns[1] = cards("3S");
        assert!(g.apply(GMove::Flip { pile: 5 }).is_err(), "a single card");
        for left in (0..FLIPS).rev() {
            g.apply(GMove::Flip { pile: 4 }).unwrap();
            assert_eq!(g.flips_left(), left);
        }
        assert_eq!(g.columns[0], cards("2S 9H 5D"));
        assert!(g.apply(GMove::Flip { pile: 4 }).is_err());
        assert_eq!(g.moves(), 4);
    }

    #[test]
    fn practice_has_no_limit() {
        let mut g = Capsize::empty(Deck::Short);
        g.columns[0] = cards("2S 9H 5D");
        g.set_practice(true);
        for n in 1..=9 {
            g.apply(GMove::Flip { pile: 4 }).unwrap();
            assert_eq!((g.flips_used(), g.flips_left()), (n, FLIPS));
        }
        let mut full = Capsize::new(Deck::Short, 3);
        full.set_practice(true);
        full.apply(GMove::Flip { pile: 4 }).unwrap();
        assert_eq!(Capsize::load_text(&full.save_text()), Some(full.clone()));
        full.set_practice(false);
        assert_eq!(full.flips_left(), FLIPS - 1, "flips already used still count");
        // A game saved by version 0.1.
        let old = full.save_text().replace("flips_used=1\npractice=0\n", "");
        assert_eq!(Capsize::load_text(&old), Some(full));
    }

    #[test]
    fn legal_moves_apply() {
        for deck in Deck::ALL {
            for seed in 0..40 {
                let g = Capsize::new(deck, seed);
                for m in g.legal_moves() {
                    assert!(g.clone().apply(m).is_ok(), "{deck:?} #{seed}: {m:?}");
                }
            }
        }
    }

    #[test]
    fn the_guided_game_leads_to_a_win() {
        let mut g = Capsize::lesson();
        assert!(Capsize::load_text(&g.save_text()).is_some(), "it can be saved");
        assert_eq!(g.auto_move(), None, "nothing goes home before the first move");
        while let Some(mv) = g.lesson_move() {
            // Every other move is refused, except into another empty column.
            for other in g.legal_moves() {
                let mut after = g.clone();
                after.apply(other).unwrap();
                let same_card = matches!((mv, other), (GMove::Cards { from: a, to: t, .. }, GMove::Cards { from: b, to: u, .. })
                    if a == b && g.piles()[t].is_empty() && g.piles()[u].is_empty());
                assert_eq!(g.lesson_allows(&after), other == mv || same_card, "{other:?}");
            }
            g.apply(mv).unwrap();
            g.auto_all();
        }
        assert!(g.is_won());
        assert_eq!((g.moves(), g.flips_used()), (3, 1));
    }

    #[test]
    fn finds_the_move_between_two_positions() {
        let mut g = Capsize::new(Deck::Short, 5);
        g.auto_all();
        for m in g.legal_moves() {
            let mut after = g.clone();
            after.apply(m).unwrap();
            after.auto_all();
            let found = move_between(&g, &after).expect("one move apart");
            let mut again = g.clone();
            again.apply(found).unwrap();
            again.auto_all();
            assert_eq!(again.layout_key(), after.layout_key());
        }
        assert_eq!(move_between(&g, &g), None);
    }
}
