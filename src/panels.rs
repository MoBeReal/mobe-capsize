//! The Game menu, Settings and Statistics panels. (How to play is in src/guide.rs.)
//!
//! Each panel is described as a list of widgets (where they are and what they do);
//! the same list is used to draw it and to handle clicks, so the two always agree.

use crate::board::{tall, touch, Area, Board};
use crate::draw::*;
use crate::settings::{self, Animations, CardStyle};
use crate::sound::Sfx;
use crate::{format_time, App, Panel};
use macroquad::prelude::*;
use mobe_capsize::game::{Deck, Level};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Nothing,
    Close,
    Deck(Deck),
    Level(Level),
    Practice(bool),
    NewGame,
    Restart,
    Daily,
    Rules,
    ShowWinnable(bool),
    AutoMove(bool),
    Music(bool),
    Sound(bool),
    MusicVolume,
    SoundVolume,
    Anim(Animations),
    Celebration(bool),
    Table(usize),
    Back(usize),
    FourColour(bool),
    Large(bool),
    CardStyle(settings::CardStyle),
    TestSound,
    ResetStats,
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Title,
    Label,
    Note,
    Value,
    Button { on: bool },
    Slider(f32),
    TableSwatch(usize, bool),
    BackSwatch(usize, bool),
}

struct Widget {
    area: Area,
    look: Look,
    text: String,
    action: Action,
}

/// Lays out rows of widgets inside a panel.
struct Rows<'a, 'b> {
    b: &'a Board<'b>,
    x: f32,
    w: f32,
    y: f32,
    u: f32,
    out: Vec<Widget>,
}

const NOTE_SIZE: f32 = 14.5;
const SLIDER_VALUE_W: f32 = 62.0;

impl<'a, 'b> Rows<'a, 'b> {
    fn new(b: &'a Board<'b>, panel: &Area) -> Rows<'a, 'b> {
        let u = b.ui;
        let side = if tall() { 14.0 } else { 22.0 } * u;
        Rows { b, x: panel.x + side, w: panel.w - 2.0 * side, y: panel.y + 16.0 * u, u, out: Vec::new() }
    }

    /// The finished panel: as tall as its contents, centred below the header.
    fn finish(mut self, panel: Area) -> (Area, Vec<Widget>) {
        let h = self.y - panel.y + 10.0 * self.u;
        let room = screen_height() - self.b.header_h;
        let y = self.b.header_h + ((room - h) / 2.0).max(8.0 * self.u);
        let shift = y - panel.y;
        for w in &mut self.out {
            w.area.y += shift;
        }
        (Area { y, h, ..panel }, self.out)
    }

    fn push(&mut self, area: Area, look: Look, text: impl Into<String>, action: Action) {
        self.out.push(Widget { area, look, text: text.into(), action });
    }

    fn title(&mut self, text: &str) {
        let a = Area { x: self.x, y: self.y, w: self.w, h: 40.0 * self.u };
        self.push(a, Look::Title, text, Action::Nothing);
        self.y += 46.0 * self.u;
    }

    /// A paragraph of small text, wrapped to the panel's width.
    fn note(&mut self, text: &str) {
        let size = NOTE_SIZE * self.u;
        for l in self.b.wrap(text, size, self.w) {
            let a = Area { x: self.x, y: self.y, w: self.w, h: 21.0 * self.u };
            self.push(a, Look::Note, l, Action::Nothing);
            self.y += 21.0 * self.u;
        }
        self.y += 3.0 * self.u;
    }

    /// A full-width button (or several side by side).
    fn buttons(&mut self, items: &[(&str, Action, bool)]) {
        let gap = 8.0 * self.u;
        let w = (self.w - gap * (items.len() as f32 - 1.0)) / items.len() as f32;
        for (i, (text, action, on)) in items.iter().enumerate() {
            let a = Area { x: self.x + i as f32 * (w + gap), y: self.y, w, h: (34.0 + taller()) * self.u };
            self.push(a, Look::Button { on: *on }, *text, *action);
        }
        self.y += (42.0 + taller()) * self.u;
    }

    /// A label on the left and a choice of options on the right.
    fn choice(&mut self, label: &str, items: &[(&str, Action, bool)]) {
        let h = (30.0 + taller()) * self.u;
        let label_w = self.w * if tall() { 0.42 } else { 0.46 };
        self.push(Area { x: self.x, y: self.y, w: label_w, h }, Look::Label, label, Action::Nothing);
        let gap = 5.0 * self.u;
        let room = self.w - label_w;
        let w = (room - gap * (items.len() as f32 - 1.0)) / items.len() as f32;
        for (i, (text, action, on)) in items.iter().enumerate() {
            let a = Area { x: self.x + label_w + i as f32 * (w + gap), y: self.y, w, h };
            self.push(a, Look::Button { on: *on }, *text, *action);
        }
        self.y += h + 7.0 * self.u;
    }

    fn on_off(&mut self, label: &str, value: bool, make: fn(bool) -> Action) {
        self.choice(label, &[("Off", make(false), !value), ("On", make(true), value)]);
    }

    /// A label, an on/off switch and a volume slider.
    fn volume(&mut self, label: &str, on: bool, make: fn(bool) -> Action, level: f32, slider: Action) {
        let h = (30.0 + taller()) * self.u;
        let label_w = self.w * 0.30;
        self.push(Area { x: self.x, y: self.y, w: label_w, h }, Look::Label, label, Action::Nothing);
        let sw = 46.0 * self.u;
        let toggle = Area { x: self.x + label_w, y: self.y, w: sw, h };
        self.push(toggle, Look::Button { on }, if on { "On" } else { "Off" }, make(!on));
        let sx = toggle.x + sw + 12.0 * self.u;
        let a = Area { x: sx, y: self.y, w: self.x + self.w - sx, h };
        self.push(a, Look::Slider(level), format!("{}%", (level * 100.0).round()), slider);
        self.y += h + 7.0 * self.u;
    }

    fn swatches(&mut self, label: &str, count: usize, selected: usize, backs: bool) {
        let h = 34.0 * self.u;
        let label_w = self.w * if tall() { 0.42 } else { 0.46 };
        self.push(Area { x: self.x, y: self.y, w: label_w, h }, Look::Label, label, Action::Nothing);
        let gap = 6.0 * self.u;
        let room = self.w - label_w;
        let w = ((room - gap * (count as f32 - 1.0)) / count as f32).min(h * 1.3);
        for i in 0..count {
            let a = Area { x: self.x + label_w + i as f32 * (w + gap), y: self.y, w, h };
            if backs {
                self.push(a, Look::BackSwatch(i, i == selected), CARD_BACKS[i].0, Action::Back(i));
            } else {
                self.push(a, Look::TableSwatch(i, i == selected), TABLE_COLOURS[i].0, Action::Table(i));
            }
        }
        self.y += h + 7.0 * self.u;
    }

    /// A label with a value on the right (statistics).
    fn stat(&mut self, label: &str, value: String) {
        let h = 26.0 * self.u;
        self.push(Area { x: self.x, y: self.y, w: self.w * 0.6, h }, Look::Label, label, Action::Nothing);
        self.push(
            Area { x: self.x + self.w * 0.6, y: self.y, w: self.w * 0.4, h },
            Look::Value,
            value,
            Action::Nothing,
        );
        self.y += h + 2.0 * self.u;
    }

    fn gap(&mut self, px: f32) {
        self.y += px * self.u;
    }
}

/// Fingers need taller buttons than a mouse does.
fn taller() -> f32 {
    if touch() {
        6.0
    } else {
        0.0
    }
}

impl App {
    /// The panel's frame: centred below the header, as tall as it needs.
    fn panel_area(&self, b: &Board, width: f32, height: f32) -> Area {
        let (sw, sh) = (screen_width(), screen_height());
        let w = (width * b.ui).min(sw - 20.0 * b.ui);
        let h = (height * b.ui).min(sh - b.header_h - 16.0 * b.ui);
        Area { x: (sw - w) / 2.0, y: b.header_h + ((sh - b.header_h - h) / 2.0).max(8.0 * b.ui), w, h }
    }

    fn widgets(&self, b: &Board) -> (Area, Vec<Widget>) {
        let s = &self.settings;
        match self.panel {
            Panel::Game => {
                let panel = self.panel_area(b, 440.0, 450.0);
                let mut r = Rows::new(b, &panel);
                r.title("New game");
                let fresh = self.daily.is_none();
                r.buttons(&Deck::ALL.map(|d| (d.name(), Action::Deck(d), fresh && d == s.deck)));
                r.buttons(&Level::ALL.map(|l| (l.name(), Action::Level(l), fresh && l == s.level)));
                r.note("Calm deals need 1 flip, Choppy 2, Rough 3 and Storm all 4. Any is a deal of any kind that can be won.");
                r.gap(4.0);
                r.on_off(
                    if tall() { "Unlimited flips" } else { "Practice: unlimited flips" },
                    s.practice,
                    Action::Practice,
                );
                r.note(if tall() {
                    "Practice games aren't counted in the statistics."
                } else {
                    "Practice games aren't counted in the statistics. You can switch in the middle of a game."
                });
                r.gap(6.0);
                r.buttons(&[("Deal", Action::NewGame, false), ("Restart deal", Action::Restart, false)]);
                let today = settings::today();
                let done = self.stats.daily_last == today;
                let daily =
                    format!("Daily challenge, {}{}", settings::short_date(today), if done { "  (done)" } else { "" });
                r.buttons(&[(&daily, Action::Daily, self.daily == Some(today))]);
                r.buttons(&[("How to play", Action::Rules, false), ("Close", Action::Close, false)]);
                r.finish(panel)
            }
            Panel::Settings => {
                let panel = self.panel_area(b, 560.0, 640.0);
                let mut r = Rows::new(b, &panel);
                r.title("Settings");
                r.on_off("Show if winnable", s.show_winnable, Action::ShowWinnable);
                r.on_off(
                    if tall() { "Cards go home" } else { "Auto-move to foundations" },
                    s.auto_move,
                    Action::AutoMove,
                );
                r.volume("Music", s.music, Action::Music, s.music_volume, Action::MusicVolume);
                r.volume("Sound effects", s.sound, Action::Sound, s.sound_volume, Action::SoundVolume);
                r.choice(
                    "Animations",
                    &[
                        ("Full", Action::Anim(Animations::Full), s.animations == Animations::Full),
                        ("Fast", Action::Anim(Animations::Fast), s.animations == Animations::Fast),
                        ("Minimal", Action::Anim(Animations::Minimal), s.animations == Animations::Minimal),
                    ],
                );
                r.on_off("Win celebration", s.celebration, Action::Celebration);
                r.swatches("Table colour", TABLE_COLOURS.len(), s.table, false);
                r.choice(
                    "Card style",
                    &[
                        ("Classic", Action::CardStyle(CardStyle::Classic), s.card_style == CardStyle::Classic),
                        ("Simple", Action::CardStyle(CardStyle::Simple), s.card_style == CardStyle::Simple),
                        ("Large", Action::CardStyle(CardStyle::LargeIndex), s.card_style == CardStyle::LargeIndex),
                    ],
                );
                r.swatches("Card back", CARD_BACKS.len(), s.back, true);
                r.on_off("Four-colour deck", s.four_colour, Action::FourColour);
                r.choice(
                    "Text size",
                    &[("Normal", Action::Large(false), !s.large_text), ("Large", Action::Large(true), s.large_text)],
                );
                r.gap(4.0);
                r.buttons(&[("Close", Action::Close, false)]);
                r.finish(panel)
            }
            Panel::Stats => {
                let panel = self.panel_area(b, 440.0, 610.0);
                let mut r = Rows::new(b, &panel);
                let v = self.game.deck();
                r.title(&format!("Statistics: {}", v.name().to_lowercase()));
                let g = self.stats.get(v);
                let rate = (g.won * 100 + g.played / 2).checked_div(g.played).unwrap_or(0);
                let none = || "-".to_string();
                r.stat("Games played", g.played.to_string());
                r.stat("Games won", format!("{}  ({}%)", g.won, rate));
                r.stat("Current streak", g.streak.to_string());
                r.stat("Best streak", g.best_streak.to_string());
                r.stat("Fastest win", g.best_time.map(|t| format_time(t as u64)).unwrap_or_else(none));
                r.stat("Fewest moves", g.best_moves.map(|t| t.to_string()).unwrap_or_else(none));
                r.stat("Won at par", g.perfect.to_string());
                r.gap(6.0);
                let st = &self.stats;
                r.stat("Daily challenges won", st.daily_wins.to_string());
                r.stat("Daily streak (best)", format!("{}  ({})", st.daily_streak, st.daily_best));
                r.gap(6.0);
                r.stat("Sound", if self.sound_working { "Working" } else { "Not working" }.to_string());
                r.note(&self.sound_status);
                r.gap(4.0);
                let reset = if self.confirm_reset {
                    if touch() {
                        "Tap again to reset"
                    } else {
                        "Click again to reset"
                    }
                } else if tall() {
                    "Reset these"
                } else {
                    "Reset these statistics"
                };
                r.buttons(&[("Play test sound", Action::TestSound, false), (reset, Action::ResetStats, false)]);
                r.buttons(&[("Close", Action::Close, false)]);
                r.finish(panel)
            }
            Panel::Rules | Panel::None => (Area { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }, Vec::new()),
        }
    }

    pub fn draw_panel(&self, b: &Board, m: Vec2) {
        let (sw, sh) = (screen_width(), screen_height());
        let theme = b.style.theme;
        let u = b.ui;
        draw_rectangle(0.0, b.header_h, sw, sh - b.header_h, DIM_SCREEN);
        let (panel, widgets) = self.widgets(b);
        rounded_rect(panel.x, panel.y, panel.w, panel.h, 14.0 * u, theme.panel);
        for w in &widgets {
            let a = &w.area;
            let size = 16.0 * u;
            match w.look {
                Look::Title => b.text_fit(&w.text, a, 26.0 * u, HIGHLIGHT),
                Look::Label => {
                    let d = b.text_size(&w.text, size);
                    let room = a.w - 6.0 * u;
                    let size = if d.width > room { size * room / d.width } else { size };
                    let d = b.text_size(&w.text, size);
                    b.text(&w.text, a.x, a.y + a.h / 2.0 - d.height / 2.0 + d.offset_y, size, TEXT_SOFT);
                }
                Look::Note => {
                    let small = NOTE_SIZE * u;
                    let d = b.text_size(&w.text, small);
                    b.text(&w.text, a.x, a.y + a.h / 2.0 - d.height / 2.0 + d.offset_y, small, TEXT_LIGHT);
                }
                Look::Value => {
                    let d = b.text_size(&w.text, size);
                    b.text(
                        &w.text,
                        a.x + a.w - d.width,
                        a.y + a.h / 2.0 - d.height / 2.0 + d.offset_y,
                        size,
                        TEXT_LIGHT,
                    );
                }
                Look::Button { on } => {
                    let colour = if on {
                        theme.button_on
                    } else if a.contains(m) {
                        theme.button_hover
                    } else {
                        theme.button
                    };
                    rounded_rect(a.x, a.y, a.w, a.h, 6.0 * u, colour);
                    b.text_fit(&w.text, a, size, TEXT_LIGHT);
                }
                Look::Slider(level) => {
                    let track_y = a.y + a.h / 2.0;
                    let value_w = SLIDER_VALUE_W * u;
                    let track_w = a.w - value_w;
                    rounded_rect(a.x, track_y - 3.0 * u, track_w, 6.0 * u, 3.0 * u, theme.slot);
                    rounded_rect(a.x, track_y - 3.0 * u, track_w * level, 6.0 * u, 3.0 * u, theme.button_on);
                    draw_circle(a.x + track_w * level, track_y, 9.0 * u, TEXT_LIGHT);
                    let d = b.text_size(&w.text, size);
                    b.text(&w.text, a.x + a.w - d.width, track_y - d.height / 2.0 + d.offset_y, size, TEXT_LIGHT);
                }
                Look::TableSwatch(i, on) => {
                    if on {
                        rounded_rect(a.x - 3.0 * u, a.y - 3.0 * u, a.w + 6.0 * u, a.h + 6.0 * u, 7.0 * u, HIGHLIGHT);
                    }
                    rounded_rect(a.x, a.y, a.w, a.h, 6.0 * u, TABLE_COLOURS[i].1);
                }
                Look::BackSwatch(i, on) => {
                    // A small card showing the real design.
                    let (cw, ch) = (a.h * 0.72, a.h);
                    let cx = a.x + (a.w - cw) / 2.0;
                    if on {
                        rounded_rect(
                            cx - 3.0 * u,
                            a.y - 3.0 * u,
                            cw + 6.0 * u,
                            ch + 6.0 * u,
                            cw * 0.1 + 3.0 * u,
                            HIGHLIGHT,
                        );
                    }
                    rounded_rect(cx, a.y, cw, ch, cw * 0.1, CARD_FACE);
                    let m = cw * 0.07;
                    draw_back_pattern(b, cx + m, a.y + m, cw - 2.0 * m, ch - 2.0 * m, i);
                }
            }
        }
    }

    pub fn panel_press(&mut self, b: &Board, m: Vec2) {
        let (panel, widgets) = self.widgets(b);
        if !panel.contains(m) {
            self.panel = Panel::None;
            return;
        }
        let Some(w) = widgets.iter().find(|w| w.action != Action::Nothing && w.area.contains(m)) else { return };
        let action = w.action;
        if matches!(action, Action::MusicVolume | Action::SoundVolume) {
            self.slider = Some(action);
            self.panel_drag(b, m);
            return;
        }
        self.sfx(Sfx::Click, 0.8);
        self.act(b, action);
    }

    /// Dragging a volume slider.
    pub fn panel_drag(&mut self, b: &Board, m: Vec2) {
        let Some(slider) = self.slider else { return };
        let (_, widgets) = self.widgets(b);
        let Some(w) = widgets.iter().find(|w| w.action == slider) else { return };
        let track_w = w.area.w - SLIDER_VALUE_W * b.ui;
        let level = ((m.x - w.area.x) / track_w).clamp(0.0, 1.0);
        let level = (level * 20.0).round() / 20.0; // steps of 5%
        match slider {
            Action::MusicVolume => {
                self.settings.music_volume = level;
                self.settings.music = level > 0.0 || self.settings.music;
            }
            Action::SoundVolume => {
                let changed = (self.settings.sound_volume - level).abs() > 0.001;
                self.settings.sound_volume = level;
                if changed {
                    self.sfx(Sfx::Click, 1.0); // hear the new level
                }
            }
            _ => {}
        }
    }

    fn act(&mut self, b: &Board, action: Action) {
        let s = &mut self.settings;
        match action {
            Action::Nothing => {}
            Action::Close => self.panel = Panel::None,
            Action::Deck(d) => {
                s.deck = d;
                self.save_settings();
                self.new_game(b, None, None);
                return;
            }
            Action::Level(l) => {
                s.level = l;
                self.save_settings();
                self.new_game(b, None, None);
                return;
            }
            Action::Practice(on) => {
                self.set_practice(on);
                return;
            }
            Action::NewGame => {
                self.new_game(b, None, None);
                return;
            }
            Action::Restart => {
                self.restart(b);
                return;
            }
            Action::Daily => {
                self.new_game(b, None, Some(settings::today()));
                return;
            }
            Action::Rules => self.open_guide(),
            Action::ShowWinnable(on) => s.show_winnable = on,
            Action::AutoMove(on) => s.auto_move = on,
            Action::Music(on) => s.music = on,
            Action::Sound(on) => s.sound = on,
            Action::MusicVolume | Action::SoundVolume => {}
            Action::Anim(a) => s.animations = a,
            Action::Celebration(on) => s.celebration = on,
            Action::Table(i) => s.table = i,
            Action::Back(i) => s.back = i,
            Action::FourColour(on) => s.four_colour = on,
            Action::Large(on) => s.large_text = on,
            Action::CardStyle(c) => s.card_style = c,
            Action::TestSound => {
                self.effects.push((get_time(), crate::effects::Effect::TestSound));
                self.say(if self.sound_working {
                    "Playing a test sound at full volume."
                } else {
                    "Sound isn't working, so the test can't play."
                });
            }
            Action::ResetStats => {
                if self.confirm_reset {
                    let v = self.game.deck();
                    *self.stats.game(v) = Default::default();
                    self.confirm_reset = false;
                    self.say(format!("{} statistics reset.", v.name()));
                } else {
                    self.confirm_reset = true;
                }
            }
        }
        self.save_settings();
    }
}
