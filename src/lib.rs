//! MoBe Capsize: the cards, the rules (src/game.rs) and the solver (src/solver.rs).
//!
//! Nothing in here draws anything; the window version is src/main.rs. The cards, the
//! random numbers and most of the window version come from MoBe Solitaire.

use std::time::{SystemTime, UNIX_EPOCH};

/// The game's version, from Cargo.toml.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod game;
pub mod solver;

// ---------------------------------------------------------------------------
// Cards
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suit {
    Spades,
    Hearts,
    Diamonds,
    Clubs,
}

pub const SUITS: [Suit; 4] = [Suit::Spades, Suit::Hearts, Suit::Diamonds, Suit::Clubs];

impl Suit {
    /// Position of this suit's foundation pile.
    pub fn index(self) -> usize {
        match self {
            Suit::Spades => 0,
            Suit::Hearts => 1,
            Suit::Diamonds => 2,
            Suit::Clubs => 3,
        }
    }

    pub fn is_red(self) -> bool {
        matches!(self, Suit::Hearts | Suit::Diamonds)
    }

    /// Letter used in saved games: s, h, d, c.
    pub fn letter(self) -> char {
        match self {
            Suit::Spades => 's',
            Suit::Hearts => 'h',
            Suit::Diamonds => 'd',
            Suit::Clubs => 'c',
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Suit::Spades => "spades",
            Suit::Hearts => "hearts",
            Suit::Diamonds => "diamonds",
            Suit::Clubs => "clubs",
        }
    }

    pub fn from_letter(c: char) -> Option<Suit> {
        SUITS.iter().copied().find(|s| s.letter() == c)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    pub rank: u8, // 1 = Ace ... 13 = King
    pub suit: Suit,
    pub face_up: bool,
}

impl Card {
    pub fn new(rank: u8, suit: Suit, face_up: bool) -> Card {
        Card { rank, suit, face_up }
    }

    /// Identifies one card, whichever way up it is.
    pub fn key(self) -> (usize, u8) {
        (self.suit.index(), self.rank)
    }

    pub fn rank_str(self) -> &'static str {
        const RANKS: [&str; 13] = ["A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"];
        RANKS[(self.rank - 1) as usize]
    }

    /// Plain-English name, e.g. "7 of hearts", used in messages.
    pub fn name(self) -> String {
        let rank = match self.rank {
            1 => "ace".to_string(),
            11 => "jack".to_string(),
            12 => "queen".to_string(),
            13 => "king".to_string(),
            n => n.to_string(),
        };
        format!("{} of {}", rank, self.suit.name())
    }
}

// ---------------------------------------------------------------------------
// Random numbers (small xorshift generator, so no crates are needed)
// ---------------------------------------------------------------------------

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // Mix the seed so small seeds still give well-spread numbers. The state must never
        // be zero, so its last bit is always 1; doubling the seed first keeps that from
        // making two seeds alike.
        Rng((seed.wrapping_mul(2) ^ 0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A number from 0 to n - 1.
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}

/// A game number based on the clock, for when the player doesn't pick one.
pub fn time_seed() -> u64 {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(42);
    nanos % 1_000_000_000
}
