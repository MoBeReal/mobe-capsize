//! Where everything goes on screen: card size, pile positions, how cards spread out,
//! and text in the bundled font. Worked out again every frame from the window size,
//! so the table adapts when the window is resized.

use crate::draw::Style;
use crate::settings::CardStyle;
use macroquad::prelude::*;
use mobe_capsize::game::{Capsize, PileKind, TableLayout};
use mobe_capsize::Card;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};

/// Whether the game is played with fingers. (To try the phone version on a computer, set
/// CAPSIZE_PHONE to a window size, such as 540x1065.)
pub fn touch() -> bool {
    cfg!(target_os = "android") || phone_size().is_some()
}

pub fn phone_size() -> Option<(i32, i32)> {
    static SIZE: std::sync::OnceLock<Option<(i32, i32)>> = std::sync::OnceLock::new();
    *SIZE.get_or_init(|| {
        let text = std::env::var("CAPSIZE_PHONE").ok()?;
        let (w, h) = text.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    })
}

/// A phone held upright: the table and the buttons are arranged for a tall, narrow screen.
pub fn tall() -> bool {
    touch() && screen_height() > screen_width() * 1.15
}

/// A phone or tablet held sideways: height is scarce there, so the buttons go down the right
/// side, and the boats and foundations down the left.
pub fn wide() -> bool {
    touch() && !tall()
}

/// How many of the screen's pixels make one of Android's units (160 to an inch, whatever the
/// screen). The app sets it; without it, the screen is taken for a phone's.
static DENSITY: AtomicU32 = AtomicU32::new(0);

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub fn set_density(density: f32) {
    DENSITY.store(density.to_bits(), Ordering::Relaxed);
}

fn density() -> f32 {
    let density = f32::from_bits(DENSITY.load(Ordering::Relaxed));
    if density > 0.0 {
        return density;
    }
    static TRIAL: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    let trial = *TRIAL.get_or_init(|| std::env::var("CAPSIZE_DENSITY").ok()?.parse().ok().filter(|d| *d > 0.0));
    trial.unwrap_or(screen_width().min(screen_height()) / 360.0)
}

/// Whether the detailed cards are easy to read, on a screen this size (its narrow side) with
/// cards this wide, both in Android's units. Every tablet's screen is large enough, even less
/// the bars at its edges, and no phone's is.
fn roomy(narrow_side: f32, card: f32) -> bool {
    narrow_side >= 500.0 && card >= 60.0
}

/// The style to draw cards in, for cards `cw` wide.
fn style_for(chosen: CardStyle, cw: f32) -> CardStyle {
    match chosen {
        CardStyle::Auto if !touch() => CardStyle::Classic,
        CardStyle::Auto => {
            let d = density();
            if roomy(screen_width().min(screen_height()) / d, cw / d) {
                CardStyle::Classic
            } else {
                CardStyle::LargeIndex
            }
        }
        other => other,
    }
}

/// Where the mouse or the finger is. A lifted finger isn't anywhere, so nothing stays lit
/// up after a tap.
pub fn pointer() -> Vec2 {
    if touch() && !is_mouse_button_down(MouseButton::Left) && !is_mouse_button_released(MouseButton::Left) {
        return vec2(-1.0e4, -1.0e4);
    }
    mouse_position().into()
}

#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.x && p.x <= self.x + self.w && p.y >= self.y && p.y <= self.y + self.h
    }

    /// Size of the overlap between two areas (0 when they don't touch).
    pub fn overlap(&self, other: &Area) -> f32 {
        let w = (self.x + self.w).min(other.x + other.w) - self.x.max(other.x);
        let h = (self.y + self.h).min(other.y + other.h) - self.y.max(other.y);
        if w > 0.0 && h > 0.0 {
            w * h
        } else {
            0.0
        }
    }

    pub fn pos(&self) -> Vec2 {
        vec2(self.x, self.y)
    }

    pub fn centre(&self) -> Vec2 {
        vec2(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// The smallest area covering both.
    pub fn union(&self, o: &Area) -> Area {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Area { x, y, w: (self.x + self.w).max(o.x + o.w) - x, h: (self.y + self.h).max(o.y + o.h) - y }
    }
}

/// Identifies one card: (suit, rank).
pub type Key = (usize, u8);

#[derive(Clone, Copy, Debug)]
pub struct Placed {
    pub pos: Vec2,
    pub face_up: bool,
    pub z: usize, // drawing order: higher is on top (256 for each pile, so a card's doesn't depend on other piles)
    pub pile: usize,
    pub kind: PileKind,
}

pub const BUTTON_LABEL_SIZE: f32 = 17.0;
pub const HEADER_LABELS: [&str; 7] = ["Game", "Undo", "Redo", "Hint", "Auto", "Pause", "Stats"];
pub const HEADER_ICONS: usize = 4; // settings, music, sound, how to play

/// How wide the header needs to be at normal size.
fn header_natural_width(font: &Font) -> f32 {
    let buttons: f32 = HEADER_LABELS
        .iter()
        .map(|t| measure_text(t, Some(font), BUTTON_LABEL_SIZE as u16, 1.0).width + 22.0 + 6.0)
        .sum();
    10.0 + buttons + HEADER_ICONS as f32 * (36.0 + 6.0) + 150.0
}

/// How much to enlarge fixed-size things (buttons, text, lines): larger with the Large
/// text setting, but never more than the window fits. Windows' display scaling (125%,
/// 150%...) needs nothing here: macroquad already measures the window in scaled units
/// and draws everything, text included, at the screen's full resolution.
///
/// A phone's window is measured in the screen's own tiny pixels instead, so there everything
/// follows from the screen's narrow side, taken as 360 units across.
pub fn ui_scale(font: &Font, large: bool) -> f32 {
    if touch() {
        let base = screen_width().min(screen_height()) / 360.0 * if large { 1.1 } else { 1.0 };
        // (Sideways, the panels need all of the height, so Large text can't add to it.)
        let (w, h) = if tall() { (320.0, 630.0) } else { (560.0, 360.0) };
        return base.min(screen_width() / w).min(screen_height() / h);
    }
    let wanted: f32 = if large { 1.2 } else { 1.0 };
    let fit_width = screen_width() / header_natural_width(font);
    let fit_height = screen_height() / 680.0; // the tallest panel (Settings) plus the header
    wanted.min(fit_width).min(fit_height).max(0.6)
}

/// Round a position to the nearest whole pixel of the screen. Drawing positions are in
/// window units, which on a scaled display (125%, 150%...) are more than one pixel.
pub fn snap(v: f32) -> f32 {
    let d = screen_dpi_scale();
    (v * d).round() / d
}

/// How wide the strip of buttons beside the table is on a wide screen, and how high the deal's
/// name above the boats, at normal size.
pub const RAIL_W: f32 = 92.0;
const WIDE_TITLE_H: f32 = 54.0;

pub struct Board<'a> {
    pub cw: f32, // card width
    pub ch: f32, // card height
    pub ui: f32,
    pub header_h: f32,
    pub toolbar_h: f32, // the row of buttons at the bottom of a phone's screen
    pub bottom: f32,    // columns stop here, leaving room for messages
    pub right: f32,     // the table stops here: beside it are the buttons of a wide screen
    origin: Vec2,
    unit_x: f32, // pixels per card width, across (may spread wider than a card)
    pub layout: TableLayout,
    pub font: &'a Font,
    pub style: Style,
}

impl<'a> Board<'a> {
    pub fn new(font: &'a Font, game: &Capsize, style: Style) -> Board<'a> {
        let ui = ui_scale(font, style.large_text);
        if wide() {
            return Board::new_wide(font, game, style, ui);
        }
        let (sw, sh) = (screen_width(), screen_height());
        let header_h = 48.0 * ui;
        let toolbar_h = if tall() { 62.0 * ui } else { 0.0 };
        let bottom = sh - toolbar_h - 58.0 * ui;
        let layout = if tall() { game.layout_tall() } else { game.layout() };
        let top = header_h + if tall() { 8.0 } else { 14.0 } * ui;
        let cw = (sw / layout.width).min((bottom - top) / layout.height).max(24.0 * ui);
        // If the height decides the card size, spread the piles out a little across the width.
        let unit_x = cw * (sw / (layout.width * cw)).clamp(1.0, 1.3);
        let origin = vec2((sw - layout.width * unit_x) / 2.0, top);
        let style = Style { card_style: style_for(style.card_style, cw), ..style };
        Board { cw, ch: cw * 1.4, ui, header_h, toolbar_h, bottom, right: sw, origin, unit_x, layout, font, style }
    }

    fn new_wide(font: &'a Font, game: &Capsize, style: Style, ui: f32) -> Board<'a> {
        let (sh, right) = (screen_height(), screen_width() - RAIL_W * ui);
        let (top, bottom) = (8.0 * ui, sh - 34.0 * ui);
        // Small enough that a column of nine still shows every rank.
        let cw = (right / game.layout_wide(0.0, 0.0).width).min((bottom - top) / 5.9);
        let layout = game.layout_wide((sh - 2.0 * top) / cw, WIDE_TITLE_H * ui / cw);
        let unit_x = cw * (right / (layout.width * cw)).clamp(1.0, 1.3);
        let origin = vec2((right - layout.width * unit_x) / 2.0, top);
        let style = Style { card_style: style_for(style.card_style, cw), ..style };
        let (header_h, toolbar_h) = (0.0, 0.0);
        Board { cw, ch: cw * 1.4, ui, header_h, toolbar_h, bottom, right, origin, unit_x, layout, font, style }
    }

    /// On a wide screen: where the deal's name goes, above the boats.
    pub fn title_area(&self) -> Area {
        Area { y: self.origin.y, h: WIDE_TITLE_H * self.ui, ..self.harbour_area() }
    }

    /// Top-left corner of a pile's place.
    pub fn spot(&self, pile: usize) -> Vec2 {
        let s = &self.layout.spots[pile];
        self.origin + vec2(s.x * self.unit_x, s.y * self.cw)
    }

    pub fn spot_area(&self, pile: usize) -> Area {
        let p = self.spot(pile);
        self.card_at(p)
    }

    pub fn card_at(&self, p: Vec2) -> Area {
        Area { x: p.x, y: p.y, w: self.cw, h: self.ch }
    }

    /// Spacing between cards in a column: enough to show the whole suit symbol in the
    /// corner, since suits are what matters here.
    pub fn step(&self) -> f32 {
        self.ch * if touch() { 0.46 } else { 0.31 }
    }

    /// Where each card of a pile is drawn: foundations stack up, columns spread down
    /// (closer together when the window is short of room).
    pub fn card_positions(&self, cards: &[Card], pile: usize) -> Vec<Vec2> {
        let base = self.spot(pile);
        let step = match self.layout.spots[pile].kind {
            PileKind::Foundation => 0.0,
            PileKind::Tableau => {
                let room = (self.bottom - self.ch - base.y).max(0.0);
                self.step().min(room / cards.len().saturating_sub(1).max(1) as f32)
            }
        };
        (0..cards.len()).map(|i| base + vec2(0.0, step * i as f32)).collect()
    }

    /// The button above a column that turns it over.
    pub fn flip_area(&self, pile: usize) -> Area {
        let p = self.spot(pile);
        let (w, h) = if tall() {
            (1.0, 0.80)
        } else if wide() {
            (1.0, 0.62)
        } else {
            (0.62, 0.40)
        };
        let (w, h) = (w * self.cw, h * self.cw);
        Area { x: p.x + (self.cw - w) / 2.0, y: p.y - h - self.cw * 0.08, w, h }
    }

    /// Where every card on the table is drawn.
    pub fn placements(&self, game: &Capsize) -> HashMap<Key, Placed> {
        let mut map = HashMap::with_capacity(110);
        for (pile, cards) in game.piles().iter().enumerate() {
            let kind = self.layout.spots[pile].kind;
            for (i, (c, pos)) in cards.iter().zip(self.card_positions(cards, pile)).enumerate() {
                let z = pile * 256 + i;
                map.insert(c.key(), Placed { pos, face_up: c.face_up, z, pile, kind });
            }
        }
        map
    }

    /// The area a pile covers (its place if empty), as a drop target.
    pub fn pile_area(&self, game: &Capsize, pile: usize) -> Area {
        let piles = game.piles();
        let positions = self.card_positions(piles[pile], pile);
        positions.iter().fold(self.spot_area(pile), |a, p| a.union(&self.card_at(*p)))
    }

    /// The area for moves, par and time.
    pub fn info_area(&self) -> Area {
        self.region(self.layout.info)
    }

    /// The area where the boats are.
    pub fn harbour_area(&self) -> Area {
        self.region(self.layout.harbour)
    }

    fn region(&self, [x, y, w, h]: [f32; 4]) -> Area {
        let p = self.origin + vec2(x * self.unit_x, y * self.cw);
        Area { x: p.x, y: p.y, w: w * self.unit_x - (self.unit_x - self.cw), h: h * self.cw }
    }

    // ----- Text, always in the bundled font -----

    pub fn text_size(&self, text: &str, size: f32) -> TextDimensions {
        measure_text(text, Some(self.font), size.round().max(1.0) as u16, 1.0)
    }

    /// Text with its baseline at y. `aspect` below 1 squeezes it sideways.
    pub fn text_ex(&self, text: &str, x: f32, y: f32, size: f32, aspect: f32, color: Color) {
        // Glyphs placed on whole pixels stay crisp.
        draw_text_ex(
            text,
            snap(x),
            snap(y),
            TextParams {
                font: Some(self.font),
                font_size: size.round().max(1.0) as u16,
                font_scale: 1.0,
                font_scale_aspect: aspect,
                color,
                ..Default::default()
            },
        );
    }

    /// Text turned upside down, for the lower corner of a card. (x, y) is where the
    /// baseline starts; the text runs to the left of it, hanging below.
    pub fn text_turned(&self, text: &str, x: f32, y: f32, size: f32, aspect: f32, color: Color) {
        draw_text_ex(
            text,
            snap(x),
            snap(y),
            TextParams {
                font: Some(self.font),
                font_size: size.round().max(1.0) as u16,
                font_scale: 1.0,
                font_scale_aspect: aspect,
                rotation: std::f32::consts::PI,
                color,
            },
        );
    }

    pub fn text(&self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        self.text_ex(text, x, y, size, 1.0, color);
    }

    /// Text with its centre at (cx, cy).
    pub fn text_centered(&self, text: &str, cx: f32, cy: f32, size: f32, color: Color) {
        let d = self.text_size(text, size);
        self.text(text, cx - d.width / 2.0, cy - d.height / 2.0 + d.offset_y, size, color);
    }

    /// Text broken into lines no wider than `room`.
    pub fn wrap(&self, text: &str, size: f32, room: f32) -> Vec<String> {
        let mut lines = vec![String::new()];
        for word in text.split_whitespace() {
            let line = lines.last_mut().expect("there is always a line");
            let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if line.is_empty() || self.text_size(&longer, size).width <= room {
                *line = longer;
            } else {
                lines.push(word.to_string());
            }
        }
        lines
    }

    /// Text centred in an area, shrunk if it doesn't fit.
    pub fn text_fit(&self, text: &str, area: &Area, size: f32, color: Color) {
        let room = area.w - if touch() { 6.0 } else { 12.0 } * self.ui;
        let w = self.text_size(text, size).width;
        let size = if w > room && w > 0.0 { size * room / w } else { size };
        let c = area.centre();
        self.text_centered(text, c.x, c.y, size, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detailed_cards_are_for_tablets() {
        // The narrow side of the screen, and a card's width, both ways round.
        assert!(!roomy(360.0, 46.0) && !roomy(430.0, 64.0), "phones");
        assert!(roomy(752.0, 112.0) && roomy(800.0, 103.0), "a large tablet");
        assert!(roomy(528.0, 79.0) && !roomy(600.0, 56.0), "a small one, with small cards when upright");
    }
}
