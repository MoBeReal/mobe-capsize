//! The "How to play" page: the rules on a pale sky, a row of boats, and under the waves
//! how the game was found. It scrolls, and looks like the web version of Capsize, with
//! the same colours and lettering whatever the table colour.

use crate::board::{snap, touch, Area, Board};
use crate::draw::{draw_boat, draw_suit, rounded_rect, with_alpha, RED_SUIT};
use macroquad::prelude::*;
use mobe_capsize::Suit;
use std::f32::consts::PI;

const SKY: Color = Color { r: 0.682, g: 0.890, b: 0.949, a: 1.0 };
const INK: Color = Color { r: 0.024, g: 0.188, b: 0.239, a: 1.0 };
const DEEP: Color = Color { r: 0.031, g: 0.267, b: 0.333, a: 1.0 };
const TRACK: Color = Color { r: 0.055, g: 0.373, b: 0.460, a: 1.0 };
const FOAM: Color = Color { r: 0.953, g: 0.984, b: 0.988, a: 1.0 };
const THUMB: Color = Color { r: 0.300, g: 0.580, b: 0.670, a: 1.0 };
const CORAL: Color = Color { r: 1.000, g: 0.353, b: 0.212, a: 1.0 };
const CORAL_HOVER: Color = Color { r: 1.000, g: 0.478, b: 0.357, a: 1.0 };
const CORAL_INK: Color = Color { r: 0.165, g: 0.039, b: 0.008, a: 1.0 };

/// The rules. Words between ** are bold.
const RULES: [&str; 7] = [
    "Every card is face up. Only the last card of a column, the one nearest you, can move.",
    "Move it onto the next card up or down in the same suit. A 6♥ goes on the 5♥ or the 7♥.",
    "Any card can go into an empty column.",
    "**Four times per deal you can turn a whole column over**, so that its buried end comes to the front. Click the arrows above a column, or right-click it. Each flip sinks a boat.",
    "Foundations build from the ace up, by suit. Cards go home by themselves as soon as they can, which never costs you the win.",
    "Par is the fewest flips that can win the deal. Finish at par for a perfect game.",
    "Under **Game** you can choose how many flips a deal needs, or practise with unlimited flips. **Review** shows which moves cost a flip or the win, and plays the best solution.",
];

const CONTROLS: &str = "Drag a card, or click it to send it to the best place. Keyboard: the arrow keys choose a card, and Enter or Space picks it up and puts it down. **F** flips the column under the mouse, **U** undoes, **Y** redoes, **H** gives a hint, **A** sends cards home, **N** deals a new game, **R** restarts, **V** reviews the game, **P** pauses, **M** and **S** switch the music and sounds, and **F1** opens this page. With real cards, deal ace to 9 into seven columns, or the whole pack into ten.";

/// What differs when playing with fingers.
const FLIP_RULE_TOUCH: &str = "**Four times per deal you can turn a whole column over**, so that its buried end comes to the front. Tap the arrows above a column. Each flip sinks a boat.";
const CONTROLS_TOUCH: &str = "Tap a card to send it to the best place, or drag it where you want it. **Undo** goes back as far as you like, and **Hint** shows a move that leads to a win. With real cards, deal ace to 9 into seven columns, or the whole pack into ten.";

fn rules() -> [&'static str; 7] {
    let mut rules = RULES;
    if touch() {
        rules[3] = FLIP_RULE_TOUCH;
    }
    rules
}

/// Short-deck deals that can be won, by the number of flips allowed.
const CHANCES: [(&str, f32); 5] =
    [("No flips", 15.5), ("1 flip", 64.9), ("2 flips", 95.1), ("3 flips", 99.5), ("4 flips", 99.9)];

const CHART_NOTE: &str = "10,000 random deals, each searched until it was solved or every possible position had been tried. None was left undecided.";

const STORY: [&str; 3] = [
    "A program tried 13,620 sets of solitaire rules. It mixed deck sizes, column counts, building rules, spare cells and four kinds of special move, and scored each on six things: are deals winnable, does planning beat grabbing, is careless play punished, is it the right length, are there enough choices, and does the special move matter?",
    "These rules came first. The flip works because columns may build up or down: a run built the wrong way round is not a mistake, since one flip puts it right. With building down only, four flips win about 90% of deals instead of 99.9%.",
    "With four flips, a simulated player looking one move ahead won 11% of short deals. One checking 400 positions at a time won 97%. In the full deck those fell to 1% and 83%.",
];

const STORY_NOTE: &str = "The players are programs, so how hard it feels to a person is another matter. The scoring reflects one taste and rewards having a special move; without that reward, the best ordinary rules scored about as well. The closest known relative found is Fortress, which also builds up or down in suit but has no flip.";

#[derive(Clone, Copy)]
enum Face {
    Title,
    Text,
    Bold,
}

/// Text of one size and colour.
#[derive(Clone, Copy)]
struct Ink {
    face: Face,
    size: f32,
    line: f32, // line height, as a multiple of the size
    color: Color,
}

pub struct Guide {
    title: Font,
    text: Font,
    bold: Font,
    scroll: f32,
    target: f32,
    thumb_grab: Option<f32>,     // dragging the scroll bar: where on it the mouse took hold
    finger: Option<(Vec2, f32)>, // scrolling with a finger: where it came down, and its height now
    speed: f32,                  // how fast the page moves on once the finger has gone
}

impl Guide {
    pub fn new() -> Guide {
        let font = |bytes: &[u8]| load_ttf_font_from_bytes(bytes).expect("the bundled fonts should load");
        Guide {
            title: font(include_bytes!("../assets/LilitaOne-Regular.ttf")),
            text: font(include_bytes!("../assets/NunitoSans-Regular.ttf")),
            bold: font(include_bytes!("../assets/NunitoSans-ExtraBold.ttf")),
            scroll: 0.0,
            target: 0.0,
            thumb_grab: None,
            finger: None,
            speed: 0.0,
        }
    }

    /// Back to the top, for when the page is opened.
    pub fn open(&mut self) {
        (self.scroll, self.target, self.thumb_grab) = (0.0, 0.0, None);
        (self.finger, self.speed) = (None, 0.0);
    }

    // ----- Input ---------------------------------------------------------------

    /// Scroll the page. Returns true when the player asks to go back to the game.
    pub fn update(&mut self, b: &Board, m: Vec2) -> bool {
        let view = screen_height() - b.header_h;
        let most = (self.page(b, false, 0.0) - view).max(0.0);
        if touch() {
            return self.finger_scroll(b, m, most);
        }
        // Windows reports the wheel in steps of 120, other systems in steps of 1.
        let wheel = mouse_wheel().1 / if cfg!(windows) { 120.0 } else { 1.0 };
        self.target -= wheel * 110.0 * b.ui;
        let held = |key: KeyCode| is_key_down(key) as u8 as f32;
        self.target += (held(KeyCode::Down) - held(KeyCode::Up)) * 900.0 * b.ui * get_frame_time();
        let pages = |key: KeyCode| is_key_pressed(key) as u8 as f32;
        let turn = pages(KeyCode::PageDown) + pages(KeyCode::Space) - pages(KeyCode::PageUp);
        self.target += turn * view * 0.85;
        if is_key_pressed(KeyCode::Home) {
            self.target = 0.0;
        }
        if is_key_pressed(KeyCode::End) {
            self.target = most;
        }
        // The scroll bar: drag it, or click beside it to jump there.
        let (lane, thumb) = self.scroll_bar(b, most);
        let mut back = false;
        if is_mouse_button_pressed(MouseButton::Left) {
            if m.y > b.header_h && self.back_button(b).contains(m) {
                back = true;
            } else if most > 0.0 && lane.contains(m) {
                self.thumb_grab = Some(if thumb.contains(m) { m.y - thumb.y } else { thumb.h / 2.0 });
            }
        }
        if !is_mouse_button_down(MouseButton::Left) {
            self.thumb_grab = None;
        }
        if let Some(grab) = self.thumb_grab {
            let room = (lane.h - thumb.h).max(1.0);
            self.target = (m.y - grab - lane.y) / room * most;
            self.scroll = self.target;
        }
        self.target = self.target.clamp(0.0, most);
        self.scroll += (self.target - self.scroll) * (get_frame_time() * 14.0).min(1.0);
        self.scroll = self.scroll.clamp(0.0, most);
        back
    }

    /// The page follows the finger, and glides on when it's flicked. True for a tap on the
    /// button back to the game.
    fn finger_scroll(&mut self, b: &Board, m: Vec2, most: f32) -> bool {
        let dt = get_frame_time().clamp(0.001, 0.1);
        let mut back = false;
        if is_mouse_button_pressed(MouseButton::Left) && m.y > b.header_h {
            self.finger = Some((m, m.y));
            self.speed = 0.0;
        }
        if let Some((start, y)) = self.finger {
            let moved = y - m.y;
            self.scroll += moved;
            self.speed += (moved / dt - self.speed) * 0.35;
            self.finger = Some((start, m.y));
            if !is_mouse_button_down(MouseButton::Left) {
                self.finger = None;
                back = (m - start).length() < 10.0 * b.ui && self.back_button(b).contains(m);
            }
        } else {
            self.scroll += self.speed * dt;
            self.speed *= (-3.2 * dt).exp();
        }
        self.scroll = self.scroll.clamp(0.0, most);
        back
    }

    /// The strip the scroll bar runs in, and the bar.
    fn scroll_bar(&self, b: &Board, most: f32) -> (Area, Area) {
        let view = screen_height() - b.header_h;
        let lane = Area { x: screen_width() - 16.0 * b.ui, y: b.header_h, w: 16.0 * b.ui, h: view };
        let h = (view * view / (view + most)).max(40.0 * b.ui);
        let y = lane.y + (view - h) * if most > 0.0 { self.scroll / most } else { 0.0 };
        (lane, Area { x: lane.x + 4.0 * b.ui, y, w: 8.0 * b.ui, h })
    }

    /// The button back to the game, at the top of the page.
    fn back_button(&self, b: &Board) -> Area {
        let (x, w) = content(b);
        let u = b.ui;
        let width = if narrow(b) { 84.0 } else { 172.0 } * u;
        Area { x: x + w - width, y: b.header_h - self.scroll + 22.0 * u, w: width, h: 44.0 * u }
    }

    // ----- Drawing ---------------------------------------------------------------

    pub fn draw(&self, b: &Board, m: Vec2, time: f32) {
        let height = self.page(b, true, time);
        let u = b.ui;
        let back = self.back_button(b);
        rounded_rect(back.x, back.y, back.w, back.h, 10.0 * u, if back.contains(m) { CORAL_HOVER } else { CORAL });
        let ink = Ink { face: Face::Bold, size: 16.0 * u, line: 1.0, color: CORAL_INK };
        let label = if narrow(b) { "Back" } else { "Back to the game" };
        let w = self.width(label, ink);
        self.plain(label, back.x + (back.w - w) / 2.0, back.y + back.h / 2.0 + ink.size * 0.35, ink);
        let most = height - (screen_height() - b.header_h);
        if most > 0.0 {
            let (_, thumb) = self.scroll_bar(b, most);
            rounded_rect(thumb.x, thumb.y, thumb.w, thumb.h, thumb.w / 2.0, with_alpha(THUMB, 0.9));
        }
    }

    /// Lay the page out, and draw it if `show`. Returns its height.
    fn page(&self, b: &Board, show: bool, time: f32) -> f32 {
        let u = b.ui;
        let (x, w) = content(b);
        let sw = screen_width();
        let top = b.header_h - self.scroll;
        let text = |face, size: f32, line, color| Ink { face, size: size * u, line, color };
        let two_columns = w >= 640.0 * u;
        let gap = 44.0 * u;
        let col_w = if two_columns { (w - gap) / 2.0 } else { w };

        // ----- The rules, on the sky.
        // Its height is needed first, for the background behind the text.
        let bullet = text(Face::Text, 16.0, 1.55, INK);
        let indent = 20.0 * u;
        let heights = rules().map(|r| self.rich(r, 0.0, 0.0, col_w - indent, bullet, false) + 10.0 * u);
        let all: f32 = heights.iter().sum();
        let mut first = RULES.len(); // how many rules go in the first column
        if two_columns {
            let tallest = |n: usize| heights[..n].iter().sum::<f32>().max(heights[n..].iter().sum());
            first = (1..RULES.len()).min_by(|&p, &q| tallest(p).total_cmp(&tallest(q))).unwrap_or(first);
        }
        let rules_h =
            if two_columns { heights[..first].iter().sum::<f32>().max(heights[first..].iter().sum()) } else { all };
        let small = text(Face::Text, 14.5, 1.55, INK);
        let controls = if touch() { CONTROLS_TOUCH } else { CONTROLS };
        let controls_h = self.rich(controls, 0.0, 0.0, w, small, false);
        let rules_top = top + 104.0 * u;
        let controls_top = rules_top + rules_h + 12.0 * u;
        let sea = controls_top + controls_h + 118.0 * u; // where the waves are
        if show {
            draw_rectangle(0.0, b.header_h, sw, screen_height(), DEEP);
            draw_rectangle(0.0, top, sw, sea - top, SKY);
            self.rich(
                "How to play",
                x,
                top + 26.0 * u,
                w,
                text(Face::Title, if narrow(b) { 36.0 } else { 42.0 }, 1.1, INK),
                true,
            );
            let mut y = rules_top;
            for (i, rule) in rules().iter().enumerate() {
                let second = i >= first;
                if i == first {
                    y = rules_top;
                }
                let cx = if second { x + col_w + gap } else { x };
                draw_circle(cx + 5.0 * u, y + bullet.size * 0.78, 3.2 * u, INK);
                self.rich(rule, cx + indent, y, col_w - indent, bullet, true);
                y += heights[i];
            }
            self.rich(controls, x, controls_top, w, small, true);
            self.fleet(b, sea, time);
        }

        // ----- How the game was found, under the waves.
        let mut y = sea + 44.0 * u;
        y += self.rich(
            "Four flips turn a hopeless game into a fair one",
            x,
            y,
            w,
            text(Face::Title, if narrow(b) { 30.0 } else { 36.0 }, 1.12, FOAM),
            show,
        );
        y += 20.0 * u;
        let mut left = y;
        let cap = text(Face::Bold, 18.0, 1.4, FOAM);
        left += self.rich("Short-deck deals that can be won, by flips allowed", x, left, col_w, cap, show) + 12.0 * u;
        for (label, percent) in CHANCES {
            if show {
                self.bar(label, percent, Area { x, y: left, w: col_w, h: 30.0 * u }, u);
            }
            left += 39.0 * u;
        }
        let pale = text(Face::Text, 14.5, 1.55, Color::new(0.84, 0.92, 0.94, 1.0));
        left += 6.0 * u;
        left += self.rich(CHART_NOTE, x, left, col_w, pale, show);
        let (cx, mut right) = if two_columns { (x + col_w + gap, y) } else { (x, left + 26.0 * u) };
        for p in STORY {
            right += self.rich(p, cx, right, col_w, text(Face::Text, 16.0, 1.55, FOAM), show) + 14.0 * u;
        }
        right += self.rich(STORY_NOTE, cx, right, col_w, pale, show);
        left.max(right) + 48.0 * u - top
    }

    fn bar(&self, label: &str, percent: f32, a: Area, u: f32) {
        let ink = Ink { face: Face::Text, size: 16.0 * u, line: 1.0, color: FOAM };
        let base = a.y + a.h / 2.0;
        self.plain(label, a.x, base + ink.size * 0.35, ink);
        let (from, value_w) = (78.0 * u, 74.0 * u);
        let track = Area { x: a.x + from, w: a.w - from - value_w, ..a };
        rounded_rect(track.x, track.y, track.w, track.h, 5.0 * u, TRACK);
        rounded_rect(track.x, track.y, track.w * percent / 100.0, track.h, 5.0 * u, CORAL);
        let value = format!("{percent:.1}%");
        let ink = Ink { face: Face::Bold, size: 19.0 * u, ..ink };
        self.plain(&value, a.x + a.w - self.width(&value, ink), base + ink.size * 0.35, ink);
    }

    /// Four boats on the waves between the two halves of the page. Now and then, one of
    /// them rolls right over. (`time` stands still with Minimal animations.)
    fn fleet(&self, b: &Board, sea: f32, time: f32) {
        let u = b.ui;
        let (x, w) = content(b);
        let turn = time / 5.0;
        let rolling = (turn as usize * 3) % 4;
        for i in 0..4 {
            let phase = time * 1.4 + i as f32 * 1.7;
            let part = turn.fract() * 5.0 / 1.6; // each roll takes 1.6 seconds
            let roll = if i == rolling && time > 5.0 && part < 1.0 { part * part * (3.0 - 2.0 * part) } else { 0.0 };
            let under = (1.0 - (roll * 2.0 * PI).cos()) / 2.0;
            let at = vec2(x + w * (i as f32 + 0.5) / 4.0, sea - 3.0 * u + phase.cos() * 2.0 * u);
            draw_boat(at, (88.0 * u).min(w / 4.2), roll * 2.0 * PI + phase.sin() * 0.05, 1.0 - 0.3 * under);
        }
        // The sea, over the bottom of the hulls (and all of a boat that's upside down).
        let sw = screen_width();
        let top = |x: f32| sea + ((x / u) / 150.0 * 2.0 * PI + time * 0.8).sin() * 5.0 * u;
        let n = 160;
        for k in 0..n {
            let (x0, x1) = (sw * k as f32 / n as f32, sw * (k + 1) as f32 / n as f32);
            let floor = sea + 96.0 * u;
            draw_triangle(vec2(x0, top(x0)), vec2(x1, top(x1)), vec2(x1, floor), DEEP);
            draw_triangle(vec2(x0, top(x0)), vec2(x1, floor), vec2(x0, floor), DEEP);
        }
    }

    // ----- Text --------------------------------------------------------------------

    fn font(&self, face: Face) -> &Font {
        match face {
            Face::Title => &self.title,
            Face::Text => &self.text,
            Face::Bold => &self.bold,
        }
    }

    fn width(&self, text: &str, ink: Ink) -> f32 {
        measure_text(text, Some(self.font(ink.face)), ink.size.round() as u16, 1.0).width
    }

    /// One piece of text with its baseline at y.
    fn plain(&self, text: &str, x: f32, y: f32, ink: Ink) {
        let params = TextParams {
            font: Some(self.font(ink.face)),
            font_size: ink.size.round() as u16,
            color: ink.color,
            ..Default::default()
        };
        draw_text_ex(text, snap(x), snap(y), params);
    }

    /// A word, whose ♥ is drawn as a red heart. Returns its width.
    fn word(&self, word: &str, x: f32, y: f32, ink: Ink, show: bool) -> f32 {
        let heart = ink.size * 0.78;
        let mut at = x;
        for (i, piece) in word.split('♥').enumerate() {
            if i > 0 {
                if show {
                    draw_suit(Suit::Hearts, at + heart * 0.5, y - ink.size * 0.33, heart * 0.82, RED_SUIT);
                }
                at += heart;
            }
            if !piece.is_empty() {
                if show {
                    self.plain(piece, at, y, ink);
                }
                at += self.width(piece, ink);
            }
        }
        at - x
    }

    /// Wrapped text, with words between ** in bold, and its top at y. Draws it if `show`.
    /// Returns its height.
    fn rich(&self, text: &str, x: f32, y: f32, w: f32, ink: Ink, show: bool) -> f32 {
        let line_h = ink.size * ink.line;
        let space = ink.size * 0.26;
        let (mut at, mut line) = (0.0, 0);
        for (i, part) in text.split("**").enumerate() {
            let ink = if i % 2 == 1 { Ink { face: Face::Bold, ..ink } } else { ink };
            for (k, word) in part.split(' ').enumerate() {
                if k > 0 {
                    at += space;
                }
                if word.is_empty() {
                    continue;
                }
                let width = self.word(word, 0.0, 0.0, ink, false);
                // Punctuation straight after bold words stays on their line.
                let joined = k == 0 && i > 0;
                if at + width > w && at > 0.0 && !joined {
                    at = 0.0;
                    line += 1;
                }
                if show {
                    let base = y + line_h * (line as f32 + 0.5) + ink.size * 0.35;
                    self.word(word, x + at, base, ink, true);
                }
                at += width;
            }
        }
        line_h * (line + 1) as f32
    }
}

/// Too narrow for the title beside a wide button.
fn narrow(b: &Board) -> bool {
    content(b).1 < 440.0 * b.ui
}

/// Where the page's content runs across the window: its left edge and width.
fn content(b: &Board) -> (f32, f32) {
    let sw = screen_width();
    let w = (900.0 * b.ui).min(sw - 2.0 * (sw * 0.04).max(20.0 * b.ui));
    ((sw - w) / 2.0, w)
}
