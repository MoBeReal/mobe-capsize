//! The Game menu, Settings, Statistics and the smaller panels. (How to play is in src/guide.rs.)
//!
//! Each panel is described as a list of widgets (where they are and what they do);
//! the same list is used to draw it and to handle clicks, so the two always agree.

use crate::board::{touch, wide, Area, Board};
use crate::draw::*;
use crate::settings::{self, Animations, CardStyle};
use crate::sound::Sfx;
use crate::updates::{self, State};
use crate::{format_time, review, App, Next, Panel};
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
    /// Open a panel.
    Open(Panel),
    /// Leave the game in progress for the next one.
    Leave,
    Lesson,
    Digit(u8),
    Rubout,
    NumberDeck(Deck),
    PlayNumber,
    Paste,
    CopyDeal,
    CopyResult,
    Month {
        back: bool,
    },
    Day(u32),
    Review,
    WatchBest,
    ShowSlip(usize),
    CheckUpdates(bool),
    LookForUpdate,
    Update,
    ReleasePage,
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Title,
    Label,
    Note,
    Value,
    Button {
        on: bool,
    },
    Slider(f32),
    TableSwatch(usize, bool),
    BackSwatch(usize, bool),
    /// A small heading over a value: the text has a line for each.
    Tally,
    /// What has been typed.
    Entry,
    /// A day in the calendar.
    Day {
        won: bool,
        on: bool,
        open: bool,
    },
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
    /// The bottom of the first column, once the second one has begun.
    first: Option<f32>,
}

/// Between the two columns of a panel on a wide screen.
const COLUMN_GAP: f32 = 20.0;
const NOTE_SIZE: f32 = 14.5;
const SLIDER_VALUE_W: f32 = 62.0;

impl<'a, 'b> Rows<'a, 'b> {
    fn new(b: &'a Board<'b>, panel: &Area) -> Rows<'a, 'b> {
        let u = b.ui;
        let side = if touch() { 14.0 } else { 22.0 } * u;
        Rows { b, x: panel.x + side, w: panel.w - 2.0 * side, y: panel.y + 16.0 * u, u, out: Vec::new(), first: None }
    }

    /// Rows for a long panel. On a wide screen it has two columns: the first takes `share` of
    /// the width, and the second starts at `next_column`.
    fn in_columns(b: &'a Board<'b>, panel: &Area, share: f32) -> Rows<'a, 'b> {
        let mut r = Rows::new(b, panel);
        if wide() {
            r.w = (r.w - COLUMN_GAP * r.u) * share;
            r.y = panel.y + 10.0 * r.u;
        }
        r
    }

    /// The rows from here on go in the second column, if there is one.
    fn next_column(&mut self, panel: &Area) {
        if wide() {
            self.first = Some(self.y);
            let end = 2.0 * panel.x + panel.w - self.x; // the margins are the same
            self.x += self.w + COLUMN_GAP * self.u;
            self.w = end - self.x;
            self.y = panel.y + 14.0 * self.u;
        }
    }

    /// The finished panel: as tall as its contents, centred below the header.
    fn finish(mut self, panel: Area) -> (Area, Vec<Widget>) {
        let end = self.first.map_or(self.y + 10.0 * self.u, |first| self.y.max(first) + 4.0 * self.u);
        let h = end - panel.y;
        let room = screen_height() - self.b.header_h;
        let y = self.b.header_h + ((room - h) / 2.0).max(if wide() { 2.0 } else { 8.0 } * self.u);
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
        let label_w = self.w * if touch() { 0.42 } else { 0.46 };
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
        let label_w = self.w * if touch() { 0.42 } else { 0.46 };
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

    /// Small figures side by side, each a heading and a value.
    fn tallies(&mut self, items: &[(&str, String)]) {
        let gap = 5.0 * self.u;
        let w = (self.w - gap * (items.len() as f32 - 1.0)) / items.len() as f32;
        let h = 42.0 * self.u;
        for (i, (label, value)) in items.iter().enumerate() {
            let a = Area { x: self.x + i as f32 * (w + gap), y: self.y, w, h };
            self.push(a, Look::Tally, format!("{label}\n{value}"), Action::Nothing);
        }
        self.y += h + 5.0 * self.u;
    }

    /// Wrapped text on the left, and a button on the right.
    fn note_button(&mut self, text: &str, button: &str, action: Action) {
        let bw = 74.0 * self.u;
        let lines = self.b.wrap(text, NOTE_SIZE * self.u, self.w - bw - 10.0 * self.u);
        let bh = (30.0 + taller()) * self.u;
        let line_h = 20.0 * self.u;
        let h = (lines.len() as f32 * line_h).max(bh);
        let top = self.y + (h - lines.len() as f32 * line_h) / 2.0;
        for (i, l) in lines.into_iter().enumerate() {
            let a = Area { x: self.x, y: top + i as f32 * line_h, w: self.w - bw, h: line_h };
            self.push(a, Look::Note, l, Action::Nothing);
        }
        let a = Area { x: self.x + self.w - bw, y: self.y + (h - bh) / 2.0, w: bw, h: bh };
        self.push(a, Look::Button { on: false }, button, action);
        self.y += h + 9.0 * self.u;
    }

    /// The days of a month, in weeks from Monday.
    fn month(&mut self, first: u32, today: u32, playing: Option<u32>, stats: &settings::Stats) {
        let gap = 5.0 * self.u;
        let w = (self.w - 6.0 * gap) / 7.0;
        let h = (32.0 + taller()) * self.u;
        for (i, name) in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].iter().enumerate() {
            let a = Area { x: self.x + i as f32 * (w + gap), y: self.y, w, h: 20.0 * self.u };
            self.push(a, Look::Tally, *name, Action::Nothing);
        }
        self.y += 23.0 * self.u;
        let start = settings::weekday(first);
        let days = settings::to_days(settings::next_month(first, false)) - settings::to_days(first);
        for d in 0..days as usize {
            let date = first + d as u32;
            let at = start + d;
            let a = Area { x: self.x + (at % 7) as f32 * (w + gap), y: self.y + (at / 7) as f32 * (h + gap), w, h };
            let open = (settings::FIRST_DAILY..=today).contains(&date);
            let look = Look::Day { won: stats.daily_won.contains(&date), on: playing == Some(date), open };
            self.push(a, look, (d + 1).to_string(), if open { Action::Day(date) } else { Action::Nothing });
        }
        // Always room for six weeks, so that the buttons stay put from month to month.
        self.y += 6.0 * (h + gap) + 4.0 * self.u;
    }

    /// The moves that went wrong, in the review.
    fn slips(&mut self, slips: &[String]) {
        for (i, text) in slips.iter().enumerate() {
            if i == review::MOST_SHOWN {
                self.note(&format!("... and {} more after that.", slips.len() - i));
                break;
            }
            self.note_button(text, "Show", Action::ShowSlip(i));
        }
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
    /// The frame of a panel with two columns on a wide screen, which otherwise is `width` wide.
    fn long_panel_area(&self, b: &Board, width: f32, height: f32) -> Area {
        self.panel_area(b, if wide() { 740.0 } else { width }, height)
    }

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
                let panel = self.long_panel_area(b, 440.0, 450.0);
                let mut r = Rows::in_columns(b, &panel, 0.5);
                r.title("New game");
                let fresh = self.daily.is_none();
                r.buttons(&Deck::ALL.map(|d| (d.name(), Action::Deck(d), fresh && d == s.deck)));
                r.buttons(&Level::ALL.map(|l| (l.name(), Action::Level(l), fresh && l == s.level)));
                r.note("Calm deals need 1 flip, Choppy 2, Rough 3 and Storm all 4. Any is a deal of any kind that can be won.");
                r.gap(4.0);
                r.on_off(
                    if touch() { "Unlimited flips" } else { "Practice: unlimited flips" },
                    s.practice,
                    Action::Practice,
                );
                r.note(if touch() {
                    "Practice games aren't counted in the statistics."
                } else {
                    "Practice games aren't counted in the statistics. You can switch in the middle of a game."
                });
                r.next_column(&panel);
                r.gap(6.0);
                r.buttons(&[("Deal", Action::NewGame, false), ("Restart deal", Action::Restart, false)]);
                let today = settings::today();
                let done = self.stats.daily_won.contains(&today);
                let daily =
                    format!("Daily challenge, {}{}", settings::short_date(today), if done { "  (done)" } else { "" });
                r.buttons(&[(&daily, Action::Daily, self.daily == Some(today))]);
                r.buttons(&[
                    ("Past challenges", Action::Open(Panel::Calendar), false),
                    ("Deal by number", Action::Open(Panel::Number), false),
                ]);
                r.buttons(&[("Review this game", Action::Review, false), ("Guided game", Action::Lesson, self.lesson)]);
                r.buttons(&[("How to play", Action::Rules, false), ("Close", Action::Close, false)]);
                r.finish(panel)
            }
            Panel::Settings => {
                let panel = self.long_panel_area(b, 560.0, 640.0);
                let mut r = Rows::in_columns(b, &panel, 0.5);
                r.title("Settings");
                r.on_off("Show if winnable", s.show_winnable, Action::ShowWinnable);
                r.on_off(
                    if touch() { "Cards go home" } else { "Auto-move to foundations" },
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
                r.next_column(&panel);
                r.swatches("Table colour", TABLE_COLOURS.len(), s.table, false);
                let styles = [
                    ("Auto", CardStyle::Auto),
                    ("Classic", CardStyle::Classic),
                    ("Simple", CardStyle::Simple),
                    ("Large", CardStyle::LargeIndex),
                ]
                .map(|(name, c)| (name, Action::CardStyle(c), s.card_style == c));
                // (In a window on a computer, Classic always suits.)
                r.choice("Card style", if touch() { &styles } else { &styles[1..] });
                r.swatches("Card back", CARD_BACKS.len(), s.back, true);
                r.on_off("Four-colour deck", s.four_colour, Action::FourColour);
                r.choice(
                    "Text size",
                    &[("Normal", Action::Large(false), !s.large_text), ("Large", Action::Large(true), s.large_text)],
                );
                r.gap(4.0);
                let update = self.updates.release.as_ref();
                let version = match update {
                    Some(new) => format!("Update to {}", new.version),
                    None => format!("Version {}", updates::VERSION),
                };
                r.buttons(&[
                    (&version, Action::Open(Panel::Updates), update.is_some()),
                    ("Close", Action::Close, false),
                ]);
                r.finish(panel)
            }
            Panel::Updates => {
                let panel = self.panel_area(b, 440.0, 300.0);
                let mut r = Rows::new(b, &panel);
                r.title(&format!("MoBe Capsize {}", updates::VERSION));
                r.note(&self.update_text());
                r.gap(4.0);
                if updates::supported() {
                    r.on_off("Look for updates", s.updates, Action::CheckUpdates);
                    let page = ("What's new", Action::ReleasePage, false);
                    match &self.updates.state {
                        State::Available => r.buttons(&[("Update now", Action::Update, true), page]),
                        State::Failed(_) => {
                            r.buttons(&[("Try again", Action::Update, true), ("Download page", page.1, false)])
                        }
                        State::Installing => r.buttons(&[("Ask again", Action::Update, false), page]),
                        State::Looking | State::Downloading(_) | State::Ready => {}
                        _ => r.buttons(&[("Look now", Action::LookForUpdate, false)]),
                    }
                }
                let later = self.updates.state == State::Available;
                r.buttons(&[(if later { "Later" } else { "Close" }, Action::Close, false)]);
                r.finish(panel)
            }
            Panel::Stats => {
                let panel = self.long_panel_area(b, 440.0, 610.0);
                let mut r = Rows::in_columns(b, &panel, 0.5);
                let v = self.game.deck();
                r.title(&format!("Statistics: {}", v.name().to_lowercase()));
                let g = self.stats.get(v);
                let rate = (g.won * 100 + g.played / 2).checked_div(g.played).unwrap_or(0);
                let none = || "-".to_string();
                r.stat("Games won", format!("{} of {}  ({}%)", g.won, g.played, rate));
                r.stat("Streak (best)", format!("{}  ({})", g.streak, g.best_streak));
                r.stat("Fastest win", g.best_time.map(|t| format_time(t as u64)).unwrap_or_else(none));
                r.stat("Fewest moves", g.best_moves.map(|t| t.to_string()).unwrap_or_else(none));
                r.stat("Won at par", g.perfect.to_string());
                r.stat("Won without hints", g.no_hints.to_string());
                r.gap(3.0);
                let names = ["No flips", "Calm", "Choppy", "Rough", "Storm"];
                let tally = |i: usize| (names[i], format!("{} of {}", g.levels[i].won, g.levels[i].played));
                r.tallies(&[0, 1, 2, 3, 4].map(tally));
                if g.levels.iter().map(|l| l.played).sum::<u32>() < g.played {
                    r.note("Levels and hints are counted since version 0.5.");
                }
                r.next_column(&panel);
                r.gap(3.0);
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
                } else if touch() {
                    "Reset these"
                } else {
                    "Reset these statistics"
                };
                r.buttons(&[("Play test sound", Action::TestSound, false), (reset, Action::ResetStats, false)]);
                r.buttons(&[("Close", Action::Close, false)]);
                r.finish(panel)
            }
            Panel::Welcome => {
                let panel = self.panel_area(b, 440.0, 300.0);
                let mut r = Rows::new(b, &panel);
                r.title("Welcome aboard!");
                r.note("In this solitaire you can turn whole columns of cards upside down. Three moves are enough to see how it works.");
                r.gap(8.0);
                r.buttons(&[("Show me how", Action::Close, true), ("Just play", Action::NewGame, false)]);
                r.finish(panel)
            }
            Panel::Leave => {
                let panel = self.panel_area(b, 440.0, 300.0);
                let mut r = Rows::new(b, &panel);
                r.title("Leave this game?");
                let streak = self.stats.get(self.game.deck()).streak;
                r.note(&if self.at_stake() && streak > 0 {
                    format!("You haven't won it yet. Leaving it ends your winning streak of {streak}.")
                } else if self.at_stake() {
                    "You haven't won it yet, so it will count as a loss.".to_string()
                } else {
                    "You'll lose the moves you've made.".to_string()
                });
                r.gap(8.0);
                let go = match self.next {
                    Some(Next::Lesson) => "Guided game".to_string(),
                    Some(Next::Daily(d)) => format!("Play {}", settings::short_date(d)),
                    Some(Next::Number(_, n)) => format!("Play #{n}"),
                    _ => "New game".to_string(),
                };
                r.buttons(&[("Keep playing", Action::Close, true), (&go, Action::Leave, false)]);
                r.buttons(&[("Review this game first", Action::Review, false)]);
                r.finish(panel)
            }
            Panel::Number => {
                let panel = self.long_panel_area(b, 400.0, 560.0);
                let mut r = Rows::in_columns(b, &panel, 0.5);
                r.title("Deal by number");
                if !self.lesson {
                    let this = format!("On the table: {} #{}", self.game.deck().name(), self.seed);
                    r.note_button(&this, "Copy", Action::CopyDeal);
                }
                r.note("The same number always gives the same cards, so you can send one to a friend.");
                r.gap(2.0);
                r.buttons(&Deck::ALL.map(|d| (d.name(), Action::NumberDeck(d), d == self.number_deck)));
                let a = Area { x: r.x, y: r.y, w: r.w, h: 42.0 * r.u };
                r.push(a, Look::Entry, self.number.as_str(), Action::Nothing);
                r.gap(50.0);
                r.next_column(&panel);
                for row in [[1, 2, 3], [4, 5, 6], [7, 8, 9]] {
                    let names = row.map(|n: u8| n.to_string());
                    r.buttons(&[0, 1, 2].map(|i| (names[i].as_str(), Action::Digit(row[i]), false)));
                }
                r.buttons(&[
                    ("Paste", Action::Paste, false),
                    ("0", Action::Digit(0), false),
                    ("Delete", Action::Rubout, false),
                ]);
                r.gap(4.0);
                r.buttons(&[("Play", Action::PlayNumber, !self.number.is_empty()), ("Close", Action::Close, false)]);
                r.finish(panel)
            }
            Panel::Calendar => {
                let panel = self.long_panel_area(b, 440.0, 500.0);
                let mut r = Rows::in_columns(b, &panel, 0.5);
                let title = settings::month_title(self.month);
                if !wide() {
                    r.title(&title);
                }
                let today = settings::today();
                r.month(self.month, today, self.daily, &self.stats);
                r.next_column(&panel);
                if wide() {
                    r.title(&title);
                }
                r.note("Days you've won are marked with a boat. Earlier days can still be won, but the streak only counts challenges won on their own day.");
                r.gap(2.0);
                r.stat("Daily streak (best)", format!("{}  ({})", self.stats.daily_streak, self.stats.daily_best));
                r.gap(4.0);
                r.buttons(&[
                    ("Earlier", Action::Month { back: true }, false),
                    ("Later", Action::Month { back: false }, false),
                    ("Close", Action::Close, false),
                ]);
                r.finish(panel)
            }
            Panel::Review => {
                let (summary, slips, best) = self.review_text();
                // On a wide screen, a list of moves goes in a column of its own.
                let beside = wide() && !slips.is_empty();
                let panel =
                    if beside { self.long_panel_area(b, 500.0, 520.0) } else { self.panel_area(b, 500.0, 520.0) };
                let mut r = if beside { Rows::in_columns(b, &panel, 0.37) } else { Rows::new(b, &panel) };
                r.title("Review");
                r.note(&summary);
                r.gap(4.0);
                if !beside {
                    r.slips(&slips);
                }
                r.gap(2.0);
                if best {
                    let label = if beside { "Best solution" } else { "Watch the best solution" };
                    r.buttons(&[(label, Action::WatchBest, false)]);
                    if self.watching_counts() {
                        r.note("Before you've won, watching it counts as a hint.");
                    }
                }
                r.buttons(&[("Close", Action::Close, false)]);
                if beside {
                    r.next_column(&panel);
                    r.slips(&slips);
                }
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
                Look::Tally => {
                    let lines: Vec<&str> = w.text.split('\n').collect();
                    if lines.len() > 1 {
                        rounded_rect(a.x, a.y, a.w, a.h, 6.0 * u, theme.slot);
                    }
                    let h = a.h / lines.len() as f32;
                    for (i, line) in lines.iter().enumerate() {
                        let inset = if lines.len() > 1 { 3.0 * u } else { 0.0 };
                        let y = a.y + i as f32 * h + if i == 0 { inset } else { -inset };
                        let colour = if i == 0 { TEXT_SOFT } else { TEXT_LIGHT };
                        b.text_fit(line, &Area { y, h, ..*a }, 13.5 * u, colour);
                    }
                }
                Look::Entry => {
                    rounded_rect(a.x, a.y, a.w, a.h, 6.0 * u, theme.slot);
                    if w.text.is_empty() {
                        b.text_fit("Type or paste a number", a, size, TEXT_SOFT);
                    } else {
                        b.text_fit(&w.text, a, 24.0 * u, TEXT_LIGHT);
                    }
                }
                Look::Day { won, on, open } => {
                    let colour = match (on, open) {
                        (true, _) => theme.button_on,
                        (_, false) => theme.panel,
                        _ if a.contains(m) => theme.button_hover,
                        _ => theme.button,
                    };
                    rounded_rect(a.x, a.y, a.w, a.h, 6.0 * u, colour);
                    let ink = if open { TEXT_LIGHT } else { theme.slot_mark };
                    if won {
                        b.text_centered(&w.text, a.x + a.w * 0.27, a.y + a.h / 2.0, 14.0 * u, ink);
                        draw_boat(vec2(a.x + a.w * 0.73, a.y + a.h * 0.76), a.w.min(a.h) * 0.62, 0.0, 1.0);
                    } else {
                        b.text_fit(&w.text, a, size, ink);
                    }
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

    pub fn act(&mut self, b: &Board, action: Action) {
        let s = &mut self.settings;
        match action {
            Action::Nothing => {}
            Action::Close => self.panel = Panel::None,
            Action::Open(panel) => {
                self.panel = panel;
                self.number.clear();
                self.number_deck = self.game.deck();
                self.month = settings::month_start(settings::today());
                return;
            }
            Action::Leave => {
                if let Some(next) = self.next {
                    self.start(b, next);
                }
                return;
            }
            Action::Deck(d) => return self.ask_to_start(b, Next::Deck(d)),
            Action::Level(l) => return self.ask_to_start(b, Next::Level(l)),
            Action::Lesson => return self.ask_to_start(b, Next::Lesson),
            Action::Day(date) => return self.ask_to_start(b, Next::Daily(date)),
            Action::Month { back } => {
                let month = settings::next_month(self.month, back);
                if (settings::FIRST_DAILY..=settings::today()).contains(&month) {
                    self.month = month;
                }
                return;
            }
            Action::NumberDeck(d) => {
                self.number_deck = d;
                return;
            }
            Action::Digit(n) => return self.type_digit(n),
            Action::Rubout => {
                self.number.pop();
                return;
            }
            Action::Paste => return self.paste_number(),
            Action::PlayNumber => return self.play_number(b),
            Action::CopyDeal => return self.copy_deal(),
            Action::CopyResult => return self.copy_result(),
            Action::Review => return self.open_review(),
            Action::WatchBest => return self.watch_best(),
            Action::ShowSlip(i) => return self.show_slip(i),
            Action::CheckUpdates(on) => s.updates = on,
            Action::LookForUpdate => return self.updates.look(),
            Action::Update => {
                // Offered again if this doesn't finish: Android may close the game when the
                // player first allows it to install apps.
                s.update_seen.clear();
                self.updates.install();
            }
            Action::ReleasePage => return updates::open_page(),
            Action::Practice(on) => {
                self.set_practice(on);
                return;
            }
            Action::NewGame => {
                self.ask_to_start(b, Next::Deal);
                return;
            }
            Action::Restart => {
                self.restart(b);
                return;
            }
            Action::Daily => {
                self.ask_to_start(b, Next::Daily(settings::today()));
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

    /// Where things stand, for the panel with the version.
    fn update_text(&self) -> String {
        let new = self.updates.release.as_ref().map_or("", |r| r.version.as_str());
        match &self.updates.state {
            _ if !updates::supported() => "New versions are on the game's page on GitHub.".into(),
            State::Unknown => "New versions come from the game's page on GitHub.".into(),
            State::Looking => "Looking for a newer version...".into(),
            State::UpToDate => "This is the latest version.".into(),
            State::Unreachable => "GitHub didn't answer. Check the internet connection, or try again later.".into(),
            State::Available if touch() => format!(
                "Version {new} is out. Android asks you to allow it, and then closes the game: open it again to play on. Your game and statistics are kept."
            ),
            State::Available => {
                format!("Version {new} is out. The game restarts by itself, and your game and statistics are kept.")
            }
            State::Downloading(part) => format!("Downloading version {new}: {:.0}%", part * 100.0),
            State::Installing => "Android asks whether to update. Once the game has closed, open it again.".into(),
            State::Ready => format!("Version {new} is ready. You'll have it the next time you open the game."),
            State::Failed(why) => why.clone(),
        }
    }

    // ----- Deals by number ---------------------------------------------------

    fn type_digit(&mut self, n: u8) {
        if self.number == "0" {
            self.number.clear();
        }
        if self.number.len() < NUMBER_DIGITS {
            self.number.push((b'0' + n) as char);
        }
    }

    fn paste_number(&mut self) {
        let text = macroquad::miniquad::window::clipboard_get().unwrap_or_default();
        match read_deal(&text) {
            Some((deck, number)) => {
                self.number = number.to_string();
                self.number_deck = deck.unwrap_or(self.number_deck);
            }
            None => self.say("There's no deal number to paste."),
        }
    }

    fn play_number(&mut self, b: &Board) {
        match self.number.parse() {
            Ok(number) => self.ask_to_start(b, Next::Number(self.number_deck, number)),
            Err(_) => self.say("Type a number first."),
        }
    }

    fn copy_deal(&mut self) {
        let text = format!("MoBe Capsize, {} #{}", self.game.deck().name(), self.seed);
        macroquad::miniquad::window::clipboard_set(&text);
        self.say("Copied. A friend can paste it here to play the same deal.");
    }

    /// The keys a panel understands (Esc closes any of them).
    pub fn panel_keys(&mut self, b: &Board, ctrl: bool) {
        let enter = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter);
        match self.panel {
            Panel::Leave if enter => self.act(b, Action::Leave),
            Panel::Welcome if enter => self.panel = Panel::None,
            Panel::Updates if enter && self.updates.state == State::Available => self.act(b, Action::Update),
            Panel::Number if enter => self.play_number(b),
            Panel::Number if ctrl && is_key_pressed(KeyCode::V) => self.paste_number(),
            Panel::Number if ctrl && is_key_pressed(KeyCode::C) && !self.lesson => self.copy_deal(),
            Panel::Number if is_key_pressed(KeyCode::Backspace) => {
                self.number.pop();
            }
            Panel::Number => {
                for (n, keys) in DIGIT_KEYS.iter().enumerate() {
                    if keys.iter().any(|k| is_key_pressed(*k)) {
                        self.type_digit(n as u8);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Deal numbers have up to nine digits.
const NUMBER_DIGITS: usize = 9;

const DIGIT_KEYS: [[KeyCode; 2]; 10] = [
    [KeyCode::Key0, KeyCode::Kp0],
    [KeyCode::Key1, KeyCode::Kp1],
    [KeyCode::Key2, KeyCode::Kp2],
    [KeyCode::Key3, KeyCode::Kp3],
    [KeyCode::Key4, KeyCode::Kp4],
    [KeyCode::Key5, KeyCode::Kp5],
    [KeyCode::Key6, KeyCode::Kp6],
    [KeyCode::Key7, KeyCode::Kp7],
    [KeyCode::Key8, KeyCode::Kp8],
    [KeyCode::Key9, KeyCode::Kp9],
];

/// The deal named in some text: a number on its own, or after a #, as in "Full deck #123".
fn read_deal(text: &str) -> Option<(Option<Deck>, u64)> {
    // (Windows ends the text with a zero.)
    let text = text.trim_matches(|c: char| c.is_whitespace() || c == '\0');
    let after = text.split_once('#').map_or(text, |(_, rest)| rest);
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    let alone = text.contains('#') || digits.len() == after.len();
    if digits.is_empty() || digits.len() > NUMBER_DIGITS || !alone {
        return None;
    }
    let text = text.to_lowercase();
    let deck = Deck::ALL.into_iter().find(|d| text.contains(&d.name().to_lowercase()));
    Some((deck, digits.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_deals_from_text() {
        assert_eq!(read_deal(" 2026\r\n\0"), Some((None, 2026)));
        assert_eq!(read_deal("#5"), Some((None, 5)));
        assert_eq!(read_deal("MoBe Capsize, Full deck #123456789"), Some((Some(Deck::Full), 123_456_789)));
        let result = "MoBe Capsize, Short deck #42: I won it with 2 flips (par is 2), in 40 moves and 3:05.";
        assert_eq!(read_deal(result), Some((Some(Deck::Short), 42)));
        for nonsense in ["", "hello", "12 apples", "# 4", "#1234567890"] {
            assert_eq!(read_deal(nonsense), None, "{nonsense}");
        }
    }
}
