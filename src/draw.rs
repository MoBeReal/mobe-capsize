//! Drawing: colours and themes, cards, card backs, suit symbols and small icons.

use crate::board::{snap, Area, Board};
use crate::settings::CardStyle;
use macroquad::prelude::*;
use mobe_capsize::{Card, Suit};
use std::f32::consts::PI;

pub const TEXT_LIGHT: Color = Color { r: 0.95, g: 0.97, b: 0.94, a: 1.0 };
pub const TEXT_SOFT: Color = Color { r: 0.72, g: 0.80, b: 0.76, a: 1.0 };
/// Warm white card stock, with a thin grey-brown edge.
pub const CARD_FACE: Color = Color { r: 1.00, g: 0.99, b: 0.965, a: 1.0 };
pub const CARD_EDGE: Color = Color { r: 0.56, g: 0.54, b: 0.50, a: 1.0 };
pub const RED_SUIT: Color = Color { r: 0.80, g: 0.09, b: 0.12, a: 1.0 };
pub const BLACK_SUIT: Color = Color { r: 0.10, g: 0.10, b: 0.12, a: 1.0 };
pub const BLUE_SUIT: Color = Color { r: 0.10, g: 0.33, b: 0.80, a: 1.0 };
pub const GREEN_SUIT: Color = Color { r: 0.05, g: 0.52, b: 0.20, a: 1.0 };
pub const HIGHLIGHT: Color = Color { r: 1.00, g: 0.84, b: 0.20, a: 1.0 };
pub const HINT_TARGET: Color = Color { r: 0.45, g: 0.92, b: 1.00, a: 1.0 };
pub const FOCUS: Color = Color { r: 0.55, g: 0.85, b: 1.00, a: 1.0 };
pub const DIM_SCREEN: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.45 };

/// The table colours to choose from.
pub const TABLE_COLOURS: [(&str, Color); 6] = [
    ("Sea", Color { r: 0.05, g: 0.34, b: 0.42, a: 1.0 }),
    ("Green", Color { r: 0.07, g: 0.40, b: 0.23, a: 1.0 }),
    ("Blue", Color { r: 0.07, g: 0.27, b: 0.46, a: 1.0 }),
    ("Red", Color { r: 0.45, g: 0.10, b: 0.13, a: 1.0 }),
    ("Grey", Color { r: 0.22, g: 0.25, b: 0.28, a: 1.0 }),
    ("Purple", Color { r: 0.28, g: 0.14, b: 0.42, a: 1.0 }),
];

#[derive(Clone, Copy, PartialEq)]
pub enum Pattern {
    Diamond,
    Lattice,
    Circles,
    Stripes,
    Scales,
    Medallion,
}

/// The card backs to choose from: name, main colour, trim colour, pattern.
pub const CARD_BACKS: [(&str, Color, Color, Pattern); 6] = [
    (
        "Blue",
        Color { r: 0.15, g: 0.31, b: 0.65, a: 1.0 },
        Color { r: 0.46, g: 0.62, b: 0.92, a: 1.0 },
        Pattern::Diamond,
    ),
    ("Red", Color { r: 0.62, g: 0.12, b: 0.15, a: 1.0 }, Color { r: 0.92, g: 0.52, b: 0.48, a: 1.0 }, Pattern::Lattice),
    (
        "Green",
        Color { r: 0.10, g: 0.42, b: 0.26, a: 1.0 },
        Color { r: 0.52, g: 0.82, b: 0.60, a: 1.0 },
        Pattern::Circles,
    ),
    (
        "Purple",
        Color { r: 0.36, g: 0.20, b: 0.56, a: 1.0 },
        Color { r: 0.74, g: 0.60, b: 0.93, a: 1.0 },
        Pattern::Stripes,
    ),
    ("Teal", Color { r: 0.05, g: 0.40, b: 0.42, a: 1.0 }, Color { r: 0.50, g: 0.83, b: 0.80, a: 1.0 }, Pattern::Scales),
    (
        "Navy and gold",
        Color { r: 0.09, g: 0.14, b: 0.30, a: 1.0 },
        Color { r: 0.86, g: 0.70, b: 0.32, a: 1.0 },
        Pattern::Medallion,
    ),
];

fn scale(c: Color, k: f32) -> Color {
    Color { r: (c.r * k).min(1.0), g: (c.g * k).min(1.0), b: (c.b * k).min(1.0), a: 1.0 }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    Color { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: 1.0 }
}

/// The colours of one table theme, all derived from its base colour.
#[derive(Clone, Copy)]
pub struct Theme {
    pub table: Color,
    pub slot: Color,
    pub slot_mark: Color,
    pub header: Color,
    pub button: Color,
    pub button_hover: Color,
    pub button_on: Color,
    pub panel: Color,
}

impl Theme {
    pub fn new(index: usize) -> Theme {
        let base = TABLE_COLOURS[index.min(TABLE_COLOURS.len() - 1)].1;
        Theme {
            table: base,
            slot: scale(base, 0.76),
            slot_mark: mix(base, WHITE, 0.14),
            header: scale(base, 0.52),
            button: mix(scale(base, 1.1), WHITE, 0.04),
            button_hover: mix(scale(base, 1.3), WHITE, 0.10),
            button_on: mix(base, HIGHLIGHT, 0.55),
            panel: scale(base, 0.45),
        }
    }
}

/// How cards look: theme, card back, suit colours and card style.
#[derive(Clone, Copy)]
pub struct Style {
    pub theme: Theme,
    pub back: usize,
    pub four_colour: bool,
    pub large_text: bool,
    pub card_style: CardStyle,
}

impl Style {
    pub fn suit_colour(&self, suit: Suit) -> Color {
        match (suit, self.four_colour) {
            (Suit::Hearts, _) => RED_SUIT,
            (Suit::Diamonds, true) => BLUE_SUIT,
            (Suit::Diamonds, false) => RED_SUIT,
            (Suit::Clubs, true) => GREEN_SUIT,
            _ => BLACK_SUIT,
        }
    }
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

pub fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    draw_rectangle(x + r, y, w - 2.0 * r, h, color);
    draw_rectangle(x, y + r, w, h - 2.0 * r, color);
    draw_circle(x + r, y + r, r, color);
    draw_circle(x + w - r, y + r, r, color);
    draw_circle(x + r, y + h - r, r, color);
    draw_circle(x + w - r, y + h - r, r, color);
}

/// A suit symbol centred on (cx, cy), `s` pixels tall, built from circles and triangles.
pub fn draw_suit(suit: Suit, cx: f32, cy: f32, s: f32, color: Color) {
    draw_suit_turned(suit, cx, cy, s, color, false);
}

/// A suit symbol, upside down if `turned` (for the lower half of a card). The symbols are
/// symmetric left to right, so turning one round is the same as flipping it vertically.
pub fn draw_suit_turned(suit: Suit, cx: f32, cy: f32, s: f32, color: Color, turned: bool) {
    let k = if turned { -1.0 } else { 1.0 };
    let p = |dx: f32, dy: f32| vec2(cx + dx * s, cy + k * dy * s);
    let circle = |dx: f32, dy: f32, r: f32| {
        let c = p(dx, dy);
        draw_circle(c.x, c.y, r * s, color);
    };
    match suit {
        Suit::Hearts => {
            circle(-0.26, -0.18, 0.26);
            circle(0.26, -0.18, 0.26);
            draw_triangle(p(-0.52, -0.18), p(0.52, -0.18), p(0.0, 0.5), color);
        }
        Suit::Spades => {
            circle(-0.25, 0.08, 0.25);
            circle(0.25, 0.08, 0.25);
            draw_triangle(p(-0.50, 0.08), p(0.50, 0.08), p(0.0, -0.5), color);
            draw_triangle(p(0.0, 0.05), p(-0.17, 0.5), p(0.17, 0.5), color);
        }
        Suit::Diamonds => {
            draw_triangle(p(0.0, -0.5), p(-0.36, 0.0), p(0.36, 0.0), color);
            draw_triangle(p(0.0, 0.5), p(-0.36, 0.0), p(0.36, 0.0), color);
        }
        Suit::Clubs => {
            circle(0.0, -0.24, 0.21);
            circle(-0.23, 0.06, 0.21);
            circle(0.23, 0.06, 0.21);
            circle(0.0, 0.0, 0.147);
            draw_triangle(p(0.0, -0.05), p(-0.16, 0.5), p(0.16, 0.5), color);
        }
    }
}

/// A card back's pattern on its coloured panel, inside the given rectangle. `index`
/// chooses the design (so the Settings panel can show every one).
pub fn draw_back_pattern(b: &Board, x: f32, y: f32, w: f32, h: f32, index: usize) {
    let (_, colour, trim, pattern) = CARD_BACKS[index.min(CARD_BACKS.len() - 1)];
    rounded_rect(x, y, w, h, w * 0.06, colour);
    let t = (w * 0.012).max(0.8 * b.ui);
    // A double frame line all round, as on a printed deck.
    let f = w * 0.05;
    draw_rectangle_lines(x + f, y + f, w - 2.0 * f, h - 2.0 * f, t * 1.4, trim);
    let f2 = w * 0.085;
    draw_rectangle_lines(x + f2, y + f2, w - 2.0 * f2, h - 2.0 * f2, t * 0.7, trim);
    // The patterned area inside the frame.
    let m = w * 0.12;
    let (ix, iy, iw, ih) = (x + m, y + m, w - 2.0 * m, h - 2.0 * m);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let line = |x0: f32, y0: f32, x1: f32, y1: f32, th: f32| {
        if let Some((a, c)) = clip_line(x0 - ix, y0 - iy, x1 - ix, y1 - iy, iw, ih) {
            draw_line(ix + a.0, iy + a.1, ix + c.0, iy + c.1, th, trim);
        }
    };
    match pattern {
        Pattern::Diamond => {
            // A field of small diamonds around a large one.
            let step = iw / 4.0;
            let (cols, rows) = (4, (ih / step).floor() as i32);
            let oy = iy + (ih - rows as f32 * step) / 2.0;
            for r in 0..rows {
                for c in 0..cols {
                    draw_suit(
                        Suit::Diamonds,
                        ix + (c as f32 + 0.5) * step,
                        oy + (r as f32 + 0.5) * step,
                        step * 0.55,
                        trim,
                    );
                }
            }
            draw_circle(cx, cy, iw * 0.34, colour);
            draw_circle_lines(cx, cy, iw * 0.34, t, trim);
            draw_suit(Suit::Diamonds, cx, cy, iw * 0.48, trim);
            draw_suit(Suit::Diamonds, cx, cy, iw * 0.26, colour);
        }
        Pattern::Lattice => {
            // Fine diagonal lattice with a dot in every diamond.
            let step = iw / 5.0;
            let mut k = -ih;
            while k < iw + ih {
                line(ix + k, iy, ix + k + ih, iy + ih, t);
                line(ix + k, iy + ih, ix + k + ih, iy, t);
                k += step;
            }
            let mut yy = iy + step / 2.0;
            while yy < iy + ih {
                let mut xx = ix + step / 2.0;
                while xx < ix + iw {
                    draw_circle(xx, yy, t * 1.3, trim);
                    xx += step;
                }
                yy += step;
            }
        }
        Pattern::Circles => {
            // Overlapping rings in offset rows.
            let r = iw / 4.0;
            let rows = ((ih - 2.0 * r) / (r * 1.2)).floor().max(0.0) as i32;
            let oy = iy + (ih - rows as f32 * r * 1.2 - 2.0 * r) / 2.0 + r;
            for row in 0..=rows {
                let shift = if row % 2 == 0 { 0.0 } else { r };
                let n = if row % 2 == 0 { 2 } else { 1 };
                for c in 0..n {
                    draw_circle_lines(
                        ix + r + shift + c as f32 * 2.0 * r,
                        oy + row as f32 * r * 1.2,
                        r * 0.95,
                        t,
                        trim,
                    );
                    draw_circle_lines(
                        ix + r + shift + c as f32 * 2.0 * r,
                        oy + row as f32 * r * 1.2,
                        r * 0.45,
                        t * 0.7,
                        trim,
                    );
                }
            }
        }
        Pattern::Stripes => {
            // Diagonal pinstripes with a plain band across the middle.
            let step = iw / 7.0;
            let mut k = -ih;
            while k < iw + ih {
                line(ix + k, iy, ix + k + ih, iy + ih, t * 1.2);
                k += step;
            }
            let band = ih * 0.14;
            draw_rectangle(ix, cy - band / 2.0, iw, band, colour);
            draw_rectangle_lines(ix, cy - band / 2.0, iw, band, t, trim);
            draw_circle(cx, cy, band * 0.28, trim);
        }
        Pattern::Scales => {
            // Fish scales: rows of half circles, each row shifted half a scale.
            let r = iw / 6.0;
            let mut row = 0;
            let mut yy = iy;
            while yy < iy + ih + r {
                let shift = if row % 2 == 0 { 0.0 } else { r };
                let mut xx = ix - r + shift;
                while xx < ix + iw + r {
                    arc_in(xx, yy, r, 0.0, PI, t, trim, (ix, iy, iw, ih));
                    xx += 2.0 * r;
                }
                yy += r * 0.9;
                row += 1;
            }
        }
        Pattern::Medallion => {
            // Rings with spokes in the middle, small diamonds in the corners.
            let r = iw * 0.40;
            draw_circle_lines(cx, cy, r, t * 1.5, trim);
            draw_circle_lines(cx, cy, r * 0.88, t * 0.7, trim);
            draw_circle_lines(cx, cy, r * 0.42, t * 1.2, trim);
            for i in 0..16 {
                let a = i as f32 * PI / 8.0;
                let (sn, cs) = a.sin_cos();
                draw_line(
                    cx + cs * r * 0.46,
                    cy + sn * r * 0.46,
                    cx + cs * r * 0.84,
                    cy + sn * r * 0.84,
                    t * 0.8,
                    trim,
                );
            }
            draw_suit(Suit::Diamonds, cx, cy, r * 0.5, trim);
            let d = iw * 0.16;
            for (px, py) in [
                (ix + d * 0.6, iy + d * 0.6),
                (ix + iw - d * 0.6, iy + d * 0.6),
                (ix + d * 0.6, iy + ih - d * 0.6),
                (ix + iw - d * 0.6, iy + ih - d * 0.6),
            ] {
                draw_suit(Suit::Diamonds, px, py, d, trim);
            }
            for (py, k) in [(cy - r - (cy - r - iy) / 2.0, 1.0), (cy + r + (iy + ih - cy - r) / 2.0, -1.0)] {
                draw_suit_turned(Suit::Spades, cx, py, d * 0.9, trim, k < 0.0);
            }
        }
    }
}

/// Part of a circle's outline from angle `a0` to `a1`, drawn only inside the rectangle.
#[allow(clippy::too_many_arguments)]
fn arc_in(cx: f32, cy: f32, r: f32, a0: f32, a1: f32, t: f32, color: Color, (x, y, w, h): (f32, f32, f32, f32)) {
    let steps = 10;
    let point = |i: i32| {
        let a = a0 + (a1 - a0) * i as f32 / steps as f32;
        (cx + r * a.cos(), cy + r * a.sin())
    };
    for i in 0..steps {
        let (p, q) = (point(i), point(i + 1));
        if let Some((a, c)) = clip_line(p.0 - x, p.1 - y, q.0 - x, q.1 - y, w, h) {
            draw_line(x + a.0, y + a.1, x + c.0, y + c.1, t, color);
        }
    }
}

/// Clip a line to the rectangle (0,0)-(w,h). Returns the visible part, if any.
fn clip_line(x0: f32, y0: f32, x1: f32, y1: f32, w: f32, h: f32) -> Option<((f32, f32), (f32, f32))> {
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    let (dx, dy) = (x1 - x0, y1 - y0);
    for (p, q) in [(-dx, x0), (dx, w - x0), (-dy, y0), (dy, h - y0)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
        }
    }
    (t0 < t1).then_some(((x0 + t0 * dx, y0 + t0 * dy), (x0 + t1 * dx, y0 + t1 * dy)))
}

/// A filled rounded rectangle whose parts don't overlap, so it can be see-through
/// (for shadows) without darker patches where the pieces meet.
pub fn rounded_rect_soft(x: f32, y: f32, w: f32, h: f32, r: f32, color: Color) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    draw_rectangle(x + r, y, w - 2.0 * r, h, color);
    draw_rectangle(x, y + r, r, h - 2.0 * r, color);
    draw_rectangle(x + w - r, y + r, r, h - 2.0 * r, color);
    let steps = 6;
    for (ccx, ccy, start) in
        [(x + r, y + r, PI), (x + w - r, y + r, 1.5 * PI), (x + w - r, y + h - r, 0.0), (x + r, y + h - r, 0.5 * PI)]
    {
        for i in 0..steps {
            let a0 = start + 0.5 * PI * i as f32 / steps as f32;
            let a1 = start + 0.5 * PI * (i + 1) as f32 / steps as f32;
            draw_triangle(
                vec2(ccx, ccy),
                vec2(ccx + r * a0.cos(), ccy + r * a0.sin()),
                vec2(ccx + r * a1.cos(), ccy + r * a1.sin()),
                color,
            );
        }
    }
}

/// The shadow under a card or a run of cards `h` tall. `lift` is 0 for a card lying on
/// the table and 1 for cards in the player's hand, which cast a larger, softer shadow.
pub fn card_shadow(b: &Board, x: f32, y: f32, h: f32, lift: f32) {
    let (w, r) = (b.cw, b.cw * 0.08);
    let near = w * (0.012 + 0.05 * lift);
    rounded_rect_soft(x + near * 0.6, y + near, w, h, r, with_alpha(BLACK, 0.20 - 0.04 * lift));
    let far = w * (0.03 + 0.07 * lift);
    rounded_rect_soft(x + far * 0.6, y + far, w, h, r * 1.2, with_alpha(BLACK, 0.07));
}

/// The card's paper: a thin edge and a warm white face.
fn card_paper(b: &Board, x: f32, y: f32, w: f32) {
    let (h, u) = (b.ch, b.ui);
    let r = b.cw * 0.08;
    rounded_rect(x, y, w, h, r.min(w / 2.0), CARD_EDGE);
    rounded_rect(x + u, y + u, w - 2.0 * u, h - 2.0 * u, (r - u).min(w / 2.0 - u), CARD_FACE);
}

pub fn draw_card(b: &Board, card: &Card, x: f32, y: f32) {
    // Whole pixels keep the edges and lettering crisp.
    let (x, y) = (snap(x), snap(y));
    card_shadow(b, x, y, b.ch, 0.0);
    card_paper(b, x, y, b.cw);
    if card.face_up {
        crate::cards::draw_face(b, card, x, y);
    } else {
        let m = b.cw * 0.06;
        draw_back_pattern(b, x + m, y + m, b.cw - 2.0 * m, b.ch - 2.0 * m, b.style.back);
    }
}

/// A card squeezed sideways to `sx` of its width (1.0 = normal), for the flip animation.
pub fn draw_card_squeezed(b: &Board, card: &Card, x: f32, y: f32, sx: f32) {
    if sx > 0.97 {
        draw_card(b, card, x, y);
        return;
    }
    let (h, u) = (b.ch, b.ui);
    let w = (b.cw * sx).max(2.0 * u);
    let x = snap(x + (b.cw - w) / 2.0);
    let y = snap(y);
    let r = (b.cw * 0.08).min(w / 2.0);
    card_paper(b, x, y, w);
    if card.face_up {
        let size = b.cw * 0.21;
        b.text_ex(
            card.rank_str(),
            x + w * 0.07,
            y + b.cw * 0.045 + size * 0.73,
            size,
            sx,
            b.style.suit_colour(card.suit),
        );
    } else {
        let m = b.cw * 0.06;
        let colour = CARD_BACKS[b.style.back.min(CARD_BACKS.len() - 1)].1;
        rounded_rect(x + m * sx, y + m, w - 2.0 * m * sx, h - 2.0 * m, r * 0.6, colour);
    }
}

/// A blank card, for the trails in the win cascade.
pub fn draw_card_stamp(b: &Board, pos: Vec2) {
    card_paper(b, snap(pos.x), snap(pos.y), b.cw);
}

/// An empty place on the table.
pub fn draw_slot(b: &Board, area: &Area) {
    rounded_rect(area.x, area.y, area.w, area.h, b.cw * 0.08, b.style.theme.slot);
}

pub fn outline(b: &Board, area: &Area, color: Color) {
    let t = 4.0 * b.ui;
    draw_rectangle_lines(area.x - t, area.y - t, area.w + 2.0 * t, area.h + 2.0 * t, t, color);
}

/// A pair of music notes, struck through when off.
pub fn draw_music_note(area: &Area, on: bool, u: f32) {
    let (cx, cy) = (area.x + area.w / 2.0, area.y + area.h / 2.0);
    let c = TEXT_LIGHT;
    draw_circle(cx - 5.0 * u, cy + 5.0 * u, 3.0 * u, c);
    draw_circle(cx + 5.0 * u, cy + 3.0 * u, 3.0 * u, c);
    draw_line(cx - 2.2 * u, cy + 5.0 * u, cx - 2.2 * u, cy - 7.0 * u, 1.6 * u, c);
    draw_line(cx + 7.8 * u, cy + 3.0 * u, cx + 7.8 * u, cy - 9.0 * u, 1.6 * u, c);
    draw_line(cx - 2.2 * u, cy - 7.0 * u, cx + 7.8 * u, cy - 9.0 * u, 3.0 * u, c);
    if !on {
        draw_line(cx - 11.0 * u, cy + 10.0 * u, cx + 11.0 * u, cy - 11.0 * u, 2.2 * u, c);
    }
}

/// A speaker: with sound waves when on, crossed out when off.
pub fn draw_speaker(area: &Area, on: bool, u: f32) {
    let (cx, cy) = (area.x + area.w / 2.0 - 3.0 * u, area.y + area.h / 2.0);
    let c = TEXT_LIGHT;
    draw_rectangle(cx - 8.0 * u, cy - 3.5 * u, 5.0 * u, 7.0 * u, c);
    draw_triangle(
        vec2(cx - 4.0 * u, cy - 3.5 * u),
        vec2(cx + 2.0 * u, cy - 8.0 * u),
        vec2(cx + 2.0 * u, cy + 8.0 * u),
        c,
    );
    draw_triangle(
        vec2(cx - 4.0 * u, cy - 3.5 * u),
        vec2(cx - 4.0 * u, cy + 3.5 * u),
        vec2(cx + 2.0 * u, cy + 8.0 * u),
        c,
    );
    if on {
        for radius in [5.0 * u, 9.0 * u] {
            let steps = 6;
            for i in 0..steps {
                let a0 = -0.8 + 1.6 * i as f32 / steps as f32;
                let a1 = -0.8 + 1.6 * (i + 1) as f32 / steps as f32;
                let (x0, y0) = (cx + 3.0 * u + radius * a0.cos(), cy + radius * a0.sin());
                let (x1, y1) = (cx + 3.0 * u + radius * a1.cos(), cy + radius * a1.sin());
                draw_line(x0, y0, x1, y1, 1.8 * u, c);
            }
        }
    } else {
        draw_line(cx + 5.0 * u, cy - 4.0 * u, cx + 12.0 * u, cy + 4.0 * u, 2.0 * u, c);
        draw_line(cx + 5.0 * u, cy + 4.0 * u, cx + 12.0 * u, cy - 4.0 * u, 2.0 * u, c);
    }
}

/// A gear, for the Settings button (`hole` is the button's colour).
pub fn draw_gear(area: &Area, u: f32, hole: Color) {
    let (cx, cy) = (area.x + area.w / 2.0, area.y + area.h / 2.0);
    let c = TEXT_LIGHT;
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::PI / 4.0;
        let (s, co) = a.sin_cos();
        draw_line(cx + co * 5.0 * u, cy + s * 5.0 * u, cx + co * 10.0 * u, cy + s * 10.0 * u, 3.6 * u, c);
    }
    draw_circle(cx, cy, 7.0 * u, c);
    draw_circle(cx, cy, 3.0 * u, hole);
}

/// Three bars, for the Statistics button on a phone.
pub fn draw_bars(area: &Area, u: f32) {
    let c = area.centre();
    for (i, h) in [8.0, 13.0, 18.0].into_iter().enumerate() {
        draw_rectangle(c.x + (i as f32 * 7.0 - 9.5) * u, c.y + (9.0 - h) * u, 5.0 * u, h * u, TEXT_LIGHT);
    }
}

/// Pause, or play while the game is paused, for the button on a phone.
pub fn draw_pause(area: &Area, paused: bool, u: f32) {
    let c = area.centre();
    if paused {
        draw_triangle(c + vec2(-6.0, -9.0) * u, c + vec2(-6.0, 9.0) * u, c + vec2(9.0, 0.0) * u, TEXT_LIGHT);
    } else {
        for x in [-7.0, 2.0] {
            draw_rectangle(c.x + x * u, c.y - 8.5 * u, 5.0 * u, 17.0 * u, TEXT_LIGHT);
        }
    }
}

/// A bright colour from a hue going round the colour wheel (0 to 1: red, yellow, green,
/// cyan, blue, magenta and back to red).
pub fn hue_colour(hue: f32) -> Color {
    let h = hue.rem_euclid(1.0) * 6.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    // Softened a little towards white, so it glows rather than glares.
    Color::new(0.25 + 0.75 * r, 0.25 + 0.75 * g, 0.25 + 0.75 * b, 1.0)
}

/// The point a fraction `s` (0 to 1) of the way round a rounded rectangle's outline,
/// clockwise from the middle of the top edge.
pub fn around_rounded_rect(a: &Area, r: f32, s: f32) -> Vec2 {
    let r = r.min(a.w / 2.0).min(a.h / 2.0);
    let (sw, sh) = (a.w - 2.0 * r, a.h - 2.0 * r);
    let arc = PI * r / 2.0;
    let total = 2.0 * (sw + sh) + 4.0 * arc;
    let mut d = s.rem_euclid(1.0) * total;
    // Pieces in order, starting at the middle of the top edge.
    let corner = |cx: f32, cy: f32, from: f32, d: f32| {
        let t = from + (d / arc) * PI / 2.0;
        vec2(cx + r * t.cos(), cy + r * t.sin())
    };
    let pieces: [(f32, &dyn Fn(f32) -> Vec2); 9] = [
        (sw / 2.0, &|d| vec2(a.x + a.w / 2.0 + d, a.y)),
        (arc, &|d| corner(a.x + a.w - r, a.y + r, -PI / 2.0, d)),
        (sh, &|d| vec2(a.x + a.w, a.y + r + d)),
        (arc, &|d| corner(a.x + a.w - r, a.y + a.h - r, 0.0, d)),
        (sw, &|d| vec2(a.x + a.w - r - d, a.y + a.h)),
        (arc, &|d| corner(a.x + r, a.y + a.h - r, PI / 2.0, d)),
        (sh, &|d| vec2(a.x, a.y + a.h - r - d)),
        (arc, &|d| corner(a.x + r, a.y + r, PI, d)),
        (sw / 2.0, &|d| vec2(a.x + r + d, a.y)),
    ];
    for (len, at) in pieces {
        if d <= len {
            return at(d);
        }
        d -= len;
    }
    vec2(a.x + a.w / 2.0, a.y)
}

// ----- The boats and the flip buttons -----

const HULL: Color = Color { r: 1.00, g: 0.42, b: 0.24, a: 1.0 };
const HULL_SHADE: Color = Color { r: 0.76, g: 0.24, b: 0.12, a: 1.0 };
const MAST: Color = Color { r: 0.45, g: 0.29, b: 0.20, a: 1.0 };
const SKY: Color = Color { r: 0.55, g: 0.80, b: 0.88, a: 1.0 };
const SEA: Color = Color { r: 0.08, g: 0.45, b: 0.56, a: 1.0 };
const FOAM: Color = Color { r: 0.72, g: 0.92, b: 0.95, a: 1.0 };

/// Where boat `i` of `n` floats: the point at the middle of its waterline.
pub fn boat_spot(area: &Area, i: usize, n: usize) -> Vec2 {
    vec2(area.x + area.w * (i as f32 + 0.5) / n as f32, area.y + area.h * 0.66)
}

/// The boats: one for each flip. A tilt of 0 is afloat, 1 is capsized, and from -2 to 0 is a
/// full roll that ends upright.
pub fn draw_harbour(b: &Board, area: &Area, tilts: &[f32], now: f32) {
    let r = b.cw * 0.08;
    rounded_rect(area.x, area.y, area.w, area.h, r, SKY);
    let slot = area.w / tilts.len() as f32;
    let size = (slot * 0.84).min(area.h * 0.62);
    for (i, &tilt) in tilts.iter().enumerate() {
        let at = boat_spot(area, i, tilts.len());
        let under = (1.0 - (tilt * PI).cos()) / 2.0; // 0 upright, 1 upside down
        let phase = now * 1.6 + i as f32 * 1.7;
        let rock = 0.05 * phase.sin() * (1.0 - 0.6 * under);
        // Afloat it sits on the water; capsized, its hull just shows above the waves.
        let y = at.y + (phase.cos() * 0.012 + 0.03 * under) * size;
        // Under water the sails shrink a little, to stay within the sea.
        draw_boat(vec2(at.x, y), size, tilt * PI + rock, 1.0 - 0.5 * under);
    }
    // The sea in front, with a wavy top edge.
    let (top, bottom) = (area.y + area.h * 0.70, area.y + area.h);
    let wave = |x: f32| top + ((x - area.x) / slot * 2.0 * PI + now * 0.9).sin() * area.h * 0.018;
    let steps = 48;
    for k in 0..steps {
        let (x0, x1) = (area.x + area.w * k as f32 / steps as f32, area.x + area.w * (k + 1) as f32 / steps as f32);
        let (y0, y1) = (wave(x0), wave(x1));
        let floor = bottom - r;
        draw_triangle(vec2(x0, y0), vec2(x1, y1), vec2(x1, floor), SEA);
        draw_triangle(vec2(x0, y0), vec2(x1, floor), vec2(x0, floor), SEA);
        draw_line(x0, y0, x1, y1, 2.0 * b.ui, FOAM);
    }
    // Rounded bottom corners to match the cards.
    rounded_rect(area.x, bottom - 3.0 * r, area.w, 3.0 * r, r, SEA);
}

/// A sailing boat about `s` wide, turned by `angle` around the middle of its waterline.
/// `sails` is how tall its sails are, from 0 to 1.
pub fn draw_boat(at: Vec2, s: f32, angle: f32, sails: f32) {
    let (sin, cos) = angle.sin_cos();
    let p = |x: f32, y: f32| {
        let y = if y < -0.10 { y * sails } else { y };
        at + vec2(x * cos - y * sin, x * sin + y * cos) * s
    };
    // Mast, then the two sails (the big one with a yellow band), then the hull.
    let (foot, head) = (p(-0.03, 0.0), p(-0.03, -0.80));
    draw_line(foot.x, foot.y, head.x, head.y, s * 0.045, MAST);
    draw_triangle(p(0.02, -0.76), p(0.02, -0.10), p(0.42, -0.10), CARD_FACE);
    draw_triangle(p(0.02, -0.28), p(0.02, -0.10), p(0.42, -0.10), HIGHLIGHT);
    draw_triangle(p(0.02, -0.28), p(0.311, -0.28), p(0.42, -0.10), HIGHLIGHT);
    draw_triangle(p(-0.09, -0.64), p(-0.09, -0.10), p(-0.36, -0.10), Color::new(0.84, 0.92, 0.95, 1.0));
    draw_triangle(p(-0.48, -0.04), p(0.48, -0.04), p(0.32, 0.17), HULL);
    draw_triangle(p(-0.48, -0.04), p(0.32, 0.17), p(-0.32, 0.17), HULL);
    draw_triangle(p(-0.403, 0.06), p(0.403, 0.06), p(0.32, 0.17), HULL_SHADE);
    draw_triangle(p(-0.403, 0.06), p(0.32, 0.17), p(-0.32, 0.17), HULL_SHADE);
}

/// Two arrows, one up and one down, for the button that turns a column over.
pub fn draw_flip_arrows(area: &Area, color: Color) {
    let c = area.centre();
    let s = area.h;
    for side in [-1.0, 1.0] {
        let x = c.x + side * s * 0.17;
        let tip = c.y + side * s * 0.32;
        draw_line(x, c.y - side * s * 0.30, x, tip - side * s * 0.16, s * 0.09, color);
        draw_triangle(
            vec2(x, tip),
            vec2(x - s * 0.13, tip - side * s * 0.2),
            vec2(x + s * 0.13, tip - side * s * 0.2),
            color,
        );
    }
}
