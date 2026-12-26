//! Card faces in the three styles: Classic (like a real deck), Simple and Large index.
//!
//! Everything is drawn from rectangles, triangles, circles and lines, so the cards stay
//! sharp at any size and the program needs no image files.

use crate::board::Board;
use crate::draw::{draw_suit, draw_suit_turned};
use crate::settings::CardStyle;
use macroquad::prelude::*;
use mobe_capsize::{Card, Suit};
use std::f32::consts::PI;

const fn rgb(r: f32, g: f32, b: f32) -> Color {
    Color { r, g, b, a: 1.0 }
}

const GOLD: Color = rgb(0.86, 0.66, 0.18);
const GOLD_DARK: Color = rgb(0.55, 0.40, 0.08);
const SKIN: Color = rgb(0.97, 0.84, 0.70);
const INK: Color = rgb(0.18, 0.13, 0.10);
const LINEN: Color = rgb(0.98, 0.96, 0.90);
const FRAME_BG: Color = rgb(0.97, 0.93, 0.82);
const LIPS: Color = rgb(0.78, 0.30, 0.30);

/// The face of a face-up card, in the chosen style. The card's outline and paper are
/// already drawn.
pub fn draw_face(b: &Board, card: &Card, x: f32, y: f32) {
    match b.style.card_style {
        CardStyle::Classic | CardStyle::Auto => classic(b, card, x, y),
        CardStyle::Simple => simple(b, card, x, y),
        CardStyle::LargeIndex => large_index(b, card, x, y),
    }
}

// ----- Simple: one big suit symbol, or a lettered frame -----

fn simple(b: &Board, card: &Card, x: f32, y: f32) {
    let (w, h, u) = (b.cw, b.ch, b.ui);
    let color = b.style.suit_colour(card.suit);
    // Corner: rank top left, small suit top right; both stay visible in a column.
    let size = w * if b.style.large_text { 0.31 } else { 0.26 };
    b.text(card.rank_str(), x + w * 0.07, y + size * 1.02, size, color);
    let corner = w * if b.style.large_text { 0.23 } else { 0.20 };
    draw_suit(card.suit, x + w * 0.83, y + w * 0.17, corner, color);

    let (cx, cy) = (x + w / 2.0, y + h * 0.60);
    if card.rank > 10 {
        let (fw, fh) = (w * 0.56, h * 0.52);
        draw_rectangle_lines(cx - fw / 2.0, cy - fh / 2.0, fw, fh, 2.0 * u, color);
        b.text_centered(card.rank_str(), cx, cy - fh * 0.1, w * 0.38, color);
        draw_suit(card.suit, cx, cy + fh * 0.27, w * 0.16, color);
    } else {
        draw_suit(card.suit, cx, cy, w * 0.42, color);
    }
}

// ----- Large index: rank and suit as big as the card allows -----

fn large_index(b: &Board, card: &Card, x: f32, y: f32) {
    let (w, h) = (b.cw, b.ch);
    let color = b.style.suit_colour(card.suit);
    let rank = card.rank_str();
    let size = w * 0.42;
    let aspect = if rank.len() > 1 { 0.72 } else { 1.0 };
    b.text_ex(rank, x + w * 0.05, y + w * 0.05 + size * 0.73, size, aspect, color);
    draw_suit(card.suit, x + w * 0.79, y + w * 0.20, w * 0.30, color);
    draw_suit(card.suit, x + w / 2.0, y + h * 0.64, w * 0.48, color);
}

// ----- Classic: like a real deck -----

fn classic(b: &Board, card: &Card, x: f32, y: f32) {
    let color = b.style.suit_colour(card.suit);
    corner_index(b, card, x, y, color);
    match card.rank {
        1 => ace(b, card.suit, x, y, color),
        2..=10 => pips(b, card, x, y, color),
        _ => court(b, card, x, y, color),
    }
}

/// Rank above suit in the top-left corner, and the same upside down in the bottom-right.
/// It fits in the strip of a card that shows in a column or a fanned waste pile.
fn corner_index(b: &Board, card: &Card, x: f32, y: f32, color: Color) {
    let (w, h) = (b.cw, b.ch);
    let big = b.style.large_text;
    let rank = card.rank_str();
    let size = w * if big { 0.225 } else { 0.21 };
    let aspect = if rank.len() > 1 { 0.8 } else { 1.0 };
    let tw = b.text_size(rank, size).width * aspect;
    let mid = w * 0.135; // the centre line of the index, from the card's left edge
    let baseline = w * 0.045 + size * 0.73;
    let suit_size = w * if big { 0.135 } else { 0.13 };
    let suit_mid = baseline + w * 0.03 + suit_size / 2.0;

    b.text_ex(rank, x + mid - tw / 2.0, y + baseline, size, aspect, color);
    draw_suit(card.suit, x + mid, y + suit_mid, suit_size, color);
    // Turned round, about the card's centre.
    b.text_turned(rank, x + w - (mid - tw / 2.0), y + h - baseline, size, aspect, color);
    draw_suit_turned(card.suit, x + w - mid, y + h - suit_mid, suit_size, color, true);
}

fn ace(b: &Board, suit: Suit, x: f32, y: f32, color: Color) {
    let (w, h, u) = (b.cw, b.ch, b.ui);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    if suit == Suit::Spades {
        // The traditional decorated ace of spades: rings and a larger pip.
        draw_circle_lines(cx, cy, w * 0.33, 1.6 * u, color);
        draw_circle_lines(cx, cy, w * 0.30, 0.8 * u, color);
        for i in 0..8 {
            let a = i as f32 * PI / 4.0 + PI / 8.0;
            draw_circle(cx + a.cos() * w * 0.33, cy + a.sin() * w * 0.33, w * 0.018, color);
        }
        draw_suit(suit, cx, cy, w * 0.46, color);
    } else {
        draw_suit(suit, cx, cy, w * 0.40, color);
    }
}

/// Where the pips go on a 2 to 10, as (column, row): columns 0 = left, 1 = centre,
/// 2 = right; rows from 0 (top) to 1 (bottom). Pips below the middle are drawn upside
/// down, as on a real card.
fn pip_layout(rank: u8) -> &'static [(u8, f32)] {
    const T: f32 = 1.0 / 3.0;
    const TT: f32 = 2.0 / 3.0;
    match rank {
        2 => &[(1, 0.0), (1, 1.0)],
        3 => &[(1, 0.0), (1, 0.5), (1, 1.0)],
        4 => &[(0, 0.0), (2, 0.0), (0, 1.0), (2, 1.0)],
        5 => &[(0, 0.0), (2, 0.0), (1, 0.5), (0, 1.0), (2, 1.0)],
        6 => &[(0, 0.0), (2, 0.0), (0, 0.5), (2, 0.5), (0, 1.0), (2, 1.0)],
        7 => &[(0, 0.0), (2, 0.0), (1, 0.25), (0, 0.5), (2, 0.5), (0, 1.0), (2, 1.0)],
        8 => &[(0, 0.0), (2, 0.0), (1, 0.25), (0, 0.5), (2, 0.5), (1, 0.75), (0, 1.0), (2, 1.0)],
        9 => &[(0, 0.0), (2, 0.0), (0, T), (2, T), (1, 0.5), (0, TT), (2, TT), (0, 1.0), (2, 1.0)],
        _ => {
            &[(0, 0.0), (2, 0.0), (1, 1.0 / 6.0), (0, T), (2, T), (0, TT), (2, TT), (1, 5.0 / 6.0), (0, 1.0), (2, 1.0)]
        }
    }
}

fn pips(b: &Board, card: &Card, x: f32, y: f32, color: Color) {
    let (w, h) = (b.cw, b.ch);
    let crowded = card.rank >= 9;
    let size = w * if crowded { 0.17 } else { 0.19 };
    let cols = [w * 0.335, w * 0.5, w * 0.665];
    let (top, bottom) = (h * 0.21, h * 0.79);
    for &(col, row) in pip_layout(card.rank) {
        let px = x + cols[col as usize];
        let py = y + top + (bottom - top) * row;
        draw_suit_turned(card.suit, px, py, size, color, row > 0.5);
    }
}

/// Draws one half of a court card's picture. `u` runs across from the centre line and
/// `v` down from the top of the frame to the middle (v = 1). The lower half is the same
/// picture turned round, so the card reads the same both ways up.
struct Half {
    cx: f32,
    top: f32,
    bottom: f32,
    s: f32,
    turned: bool,
}

impl Half {
    fn p(&self, u: f32, v: f32) -> Vec2 {
        if self.turned {
            vec2(self.cx - u * self.s, self.bottom - v * self.s)
        } else {
            vec2(self.cx + u * self.s, self.top + v * self.s)
        }
    }

    fn tri(&self, a: (f32, f32), b: (f32, f32), c: (f32, f32), col: Color) {
        draw_triangle(self.p(a.0, a.1), self.p(b.0, b.1), self.p(c.0, c.1), col);
    }

    /// A convex shape, as a fan of triangles.
    fn poly(&self, pts: &[(f32, f32)], col: Color) {
        for i in 1..pts.len() - 1 {
            self.tri(pts[0], pts[i], pts[i + 1], col);
        }
    }

    fn circle(&self, u: f32, v: f32, r: f32, col: Color) {
        let c = self.p(u, v);
        draw_circle(c.x, c.y, r * self.s, col);
    }

    fn rect(&self, u0: f32, v0: f32, u1: f32, v1: f32, col: Color) {
        let (a, b) = (self.p(u0, v0), self.p(u1, v1));
        draw_rectangle(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs(), col);
    }

    fn line(&self, a: (f32, f32), b: (f32, f32), t: f32, col: Color) {
        let (a, b) = (self.p(a.0, a.1), self.p(b.0, b.1));
        draw_line(a.x, a.y, b.x, b.y, t * self.s, col);
    }
}

/// The colours of a court figure's clothes, by suit.
fn robe_colours(suit: Suit) -> (Color, Color) {
    match suit {
        Suit::Spades => (rgb(0.17, 0.25, 0.56), rgb(0.80, 0.18, 0.20)),
        Suit::Hearts => (rgb(0.72, 0.14, 0.17), rgb(0.17, 0.25, 0.56)),
        Suit::Diamonds => (rgb(0.86, 0.55, 0.12), rgb(0.17, 0.25, 0.56)),
        Suit::Clubs => (rgb(0.13, 0.43, 0.26), rgb(0.80, 0.18, 0.20)),
    }
}

/// Jack, queen or king: a framed, double-ended picture.
fn court(b: &Board, card: &Card, x: f32, y: f32, color: Color) {
    let (w, h, u) = (b.cw, b.ch, b.ui);
    let (fx, fy, fw, fh) = (x + w * 0.25, y + h * 0.07, w * 0.5, h * 0.86);
    draw_rectangle(fx, fy, fw, fh, FRAME_BG);

    let (robe, accent) = robe_colours(card.suit);
    for turned in [false, true] {
        let half = Half { cx: fx + fw / 2.0, top: fy, bottom: fy + fh, s: fh / 2.0, turned };
        figure(&half, card.rank, robe, accent);
        // The suit, small, in the frame's corner.
        let c = half.p(-0.30, 0.12);
        draw_suit_turned(card.suit, c.x, c.y, half.s * 0.15, color, turned);
    }

    // Frame and the line between the two halves.
    draw_line(fx, fy + fh / 2.0, fx + fw, fy + fh / 2.0, 1.0 * u, GOLD_DARK);
    draw_rectangle_lines(fx, fy, fw, fh, 1.5 * u, color);
}

fn figure(p: &Half, rank: u8, robe: Color, accent: Color) {
    let (king, queen) = (rank == 13, rank == 12);

    // Long hair falls behind the queen's shoulders.
    if queen {
        p.rect(-0.16, 0.42, 0.16, 0.70, rgb(0.48, 0.24, 0.10));
    }

    // Robe, with a trim down the front and gold on the shoulders.
    p.poly(&[(-0.40, 1.0), (-0.30, 0.66), (0.30, 0.66), (0.40, 1.0)], robe);
    p.poly(&[(-0.09, 1.0), (-0.06, 0.66), (0.06, 0.66), (0.09, 1.0)], accent);
    p.line((-0.075, 0.66), (-0.105, 1.0), 0.012, GOLD);
    p.line((0.075, 0.66), (0.105, 1.0), 0.012, GOLD);
    for side in [-1.0, 1.0] {
        p.circle(side * 0.29, 0.70, 0.065, GOLD);
    }
    p.tri((-0.17, 0.65), (0.17, 0.65), (0.0, 0.80), LINEN);

    // What each one holds: a sceptre, a flower, a halberd.
    if king {
        p.line((0.30, 0.98), (0.30, 0.42), 0.03, GOLD_DARK);
        p.circle(0.30, 0.40, 0.045, GOLD);
        p.circle(0.30, 0.40, 0.018, rgb(0.80, 0.15, 0.18));
    } else if queen {
        p.line((0.25, 0.97), (0.28, 0.62), 0.018, rgb(0.20, 0.50, 0.22));
        p.tri((0.26, 0.80), (0.34, 0.74), (0.27, 0.74), rgb(0.20, 0.50, 0.22));
        for i in 0..5 {
            let a = i as f32 * 2.0 * PI / 5.0;
            p.circle(0.28 + a.cos() * 0.04, 0.58 + a.sin() * 0.04, 0.032, rgb(0.90, 0.40, 0.55));
        }
        p.circle(0.28, 0.58, 0.022, GOLD);
    } else {
        p.line((-0.31, 0.98), (-0.31, 0.30), 0.025, rgb(0.45, 0.30, 0.15));
        p.poly(&[(-0.31, 0.20), (-0.27, 0.30), (-0.31, 0.36), (-0.35, 0.30)], rgb(0.70, 0.72, 0.76));
    }

    // Neck, hair and face.
    p.rect(-0.04, 0.56, 0.04, 0.67, SKIN);
    let hair = if king {
        rgb(0.66, 0.64, 0.60)
    } else if queen {
        rgb(0.48, 0.24, 0.10)
    } else {
        rgb(0.40, 0.25, 0.12)
    };
    p.circle(0.0, 0.445, 0.14, hair);
    if !king && !queen {
        // The jack's cap: a dome above the face, with a brim and a feather.
        p.circle(0.0, 0.36, 0.13, accent);
    }
    p.circle(0.0, 0.475, 0.12, SKIN);
    for side in [-1.0, 1.0] {
        p.circle(side * 0.045, 0.46, 0.016, INK);
    }
    p.line((-0.008, 0.47), (0.0, 0.505), 0.01, rgb(0.80, 0.62, 0.50));
    p.line((-0.03, 0.535), (0.03, 0.535), 0.014, LIPS);

    if king {
        // White beard and moustache.
        p.poly(&[(-0.12, 0.50), (0.12, 0.50), (0.06, 0.62), (0.0, 0.66), (-0.06, 0.62)], rgb(0.93, 0.92, 0.88));
        p.line((-0.06, 0.52), (0.0, 0.51), 0.02, rgb(0.85, 0.84, 0.80));
        p.line((0.0, 0.51), (0.06, 0.52), 0.02, rgb(0.85, 0.84, 0.80));
        p.line((-0.03, 0.545), (0.03, 0.545), 0.012, LIPS);
        // A crown with three points and a jewel.
        p.rect(-0.13, 0.30, 0.13, 0.36, GOLD);
        p.tri((-0.13, 0.31), (-0.06, 0.31), (-0.115, 0.18), GOLD);
        p.tri((-0.045, 0.31), (0.045, 0.31), (0.0, 0.15), GOLD);
        p.tri((0.06, 0.31), (0.13, 0.31), (0.115, 0.18), GOLD);
        p.circle(0.0, 0.33, 0.02, rgb(0.80, 0.15, 0.18));
        for side in [-1.0, 1.0] {
            p.circle(side * 0.115, 0.18, 0.015, GOLD_DARK);
        }
        p.circle(0.0, 0.15, 0.015, GOLD_DARK);
    } else if queen {
        // A pearl crown.
        p.rect(-0.115, 0.31, 0.115, 0.355, GOLD);
        for (cu, cv) in [(-0.09, 0.29), (-0.045, 0.27), (0.0, 0.255), (0.045, 0.27), (0.09, 0.29)] {
            p.circle(cu, cv, 0.024, GOLD);
            p.circle(cu, cv, 0.012, LINEN);
        }
    } else {
        p.rect(-0.155, 0.335, 0.155, 0.375, GOLD);
        p.line((0.10, 0.33), (0.20, 0.22), 0.022, LINEN);
        p.line((0.20, 0.22), (0.30, 0.17), 0.018, LINEN);
        p.line((0.12, 0.32), (0.22, 0.24), 0.012, accent);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_card_has_as_many_pips_as_its_rank() {
        for rank in 2..=10u8 {
            let layout = pip_layout(rank);
            assert_eq!(layout.len(), rank as usize, "the {rank}");
            for &(col, row) in layout {
                assert!(col <= 2 && (0.0..=1.0).contains(&row), "the {rank} has a pip off the card");
            }
            // No two pips in the same place.
            for (i, a) in layout.iter().enumerate() {
                assert!(layout[i + 1..].iter().all(|b| a != b), "the {rank} has two pips on top of each other");
            }
        }
    }
}
