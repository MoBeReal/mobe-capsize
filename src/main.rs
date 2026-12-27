//! MoBe Capsize: a solitaire where you can turn whole columns over. The rules live in the
//! library (src/game.rs); this program draws the table, animates the cards and turns
//! input into moves. Most of it comes from MoBe Solitaire.
//!
//! Mouse: drag cards, or click one to send it to the best place; click the arrows above a
//! column (or right-click the column) to turn it over.
//! Keys: arrows to choose a card, Enter or Space to pick it up and put it down, F flip a
//! column, U or Ctrl+Z undo, Y or Ctrl+Y redo, H hint, A auto, N new game, R restart,
//! V look back over the game, P pause, M music, S sound effects, F1 how to play, Esc close a panel or let go of a card.
//!
//! It is also an Android app (see the android folder): there, a finger does what the mouse
//! does, and an upright screen and a wide one each have their own arrangement (`tall` and `wide` in
//! src/board.rs).

// In release builds on Windows, don't open a console window next to the game.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "android")]
mod android;
mod board;
mod cards;
mod draw;
mod effects;
mod guide;
mod icon;
mod panels;
mod review;
mod saved;
mod settings;
mod sound;
mod updates;
#[cfg(windows)]
mod windows;

use board::{pointer, tall, touch, wide, Area, Board, Key, Placed, BUTTON_LABEL_SIZE, HEADER_LABELS};
use draw::*;
use effects::{Cascade, CascadeState, Effect, Fx, Particles, Sounds};
use macroquad::prelude::*;
use mobe_capsize::game::{flips_text, move_between, Capsize, Deck, GMove, Level, PileKind, FLIPS};
use mobe_capsize::{solver, Card, SUITS};
use panels::Action;
use saved::SavedGame;
use settings::{Animations, Settings, Stats};
use sound::Sfx;
use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;
use updates::Updates;

// Timings, in seconds (shortened by the Animations setting).
/// A card sliding to its place: a little longer for a longer way.
const MOVE_TIME: f64 = 0.18;
const MOVE_TIME_PER_CARD: f64 = 0.04; // for each card's width of the way
const MOVE_TIME_MOST: f64 = 0.38;
const FLIP_TIME: f64 = 0.22;
/// Turning a whole column over.
const TURN_TIME: f64 = 0.45;
/// How long a boat takes to capsize, or to come upright again.
const CAPSIZE_TIME: f32 = 0.7;
const DEAL_STAGGER: f64 = 0.028;
/// Cards going home by themselves, one by one: how long each takes, and the time from one
/// to the next, which starts slow and quickens in a long run of cards.
const HOME_TIME: f64 = 0.42;
const HOME_GAP: f64 = 0.36;
const HOME_GAP_LEAST: f64 = 0.16;
const HOME_QUICKEN: f64 = 0.95;
/// How far through the player's own move the first card sets off for home. (A column
/// turning over always finishes first.)
const HOME_START: f64 = 0.65;
const MESSAGE_TIME: f64 = 3.5;
/// How long the Undo button's warning lasts, in seconds.
const UNDO_ALERT_TIME: f64 = 6.0;
const HINT_TIME: f64 = 3.0;
/// Pause the clock after this long without any input.
const IDLE_PAUSE: f64 = 120.0;
/// On a phone, no picture for this long means that another app was in front.
const AWAY: f32 = 1.5;

/// The font, built into the program so it looks the same on every computer.
const FONT_BYTES: &[u8] = include_bytes!("../assets/DejaVuSans-Bold.ttf");

fn window_conf() -> Conf {
    let (width, height) = start_size();
    Conf {
        window_title: "MoBe Capsize".to_owned(),
        window_width: width,
        window_height: height,
        window_resizable: true,
        high_dpi: true,  // draw at full resolution on scaled (125%, 150%...) displays
        sample_count: 4, // smooth edges
        icon: Some(make_icon()),
        ..Default::default()
    }
}

/// The window size to start with: 1100 x 820, or smaller so it fits on the screen.
/// (A 1366 x 768 laptop at 125% scaling only has room for about 1050 x 540.)
/// The window can always be resized or maximized afterwards.
fn start_size() -> (i32, i32) {
    if let Some(size) = board::phone_size() {
        return size;
    }
    let (mut w, mut h) = (1100, 820);
    if let Some((free_w, free_h)) = screen_work_area() {
        // Leave room for the window's title bar and borders.
        w = w.min(free_w - 40);
        h = h.min(free_h - 70);
    }
    (w.max(640), h.max(460))
}

/// The part of the screen not covered by the taskbar, in Windows' scaled units
/// (the same units as the window size above).
#[cfg(windows)]
fn screen_work_area() -> Option<(i32, i32)> {
    use std::ffi::c_void;
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, data: *mut c_void, win_ini: u32) -> i32;
        fn GetDC(window: *mut c_void) -> *mut c_void;
        fn ReleaseDC(window: *mut c_void, dc: *mut c_void) -> i32;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn GetDeviceCaps(dc: *mut c_void, index: i32) -> i32;
    }
    const SPI_GETWORKAREA: u32 = 0x0030;
    const LOGPIXELSX: i32 = 88;
    // SAFETY: plain Win32 queries that only fill in the structures given to them.
    unsafe {
        let mut area = Rect { left: 0, top: 0, right: 0, bottom: 0 };
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut area as *mut Rect as *mut c_void, 0) == 0 {
            return None;
        }
        // If Windows reports real pixels, convert them to scaled units.
        let screen = GetDC(std::ptr::null_mut());
        let dpi = if screen.is_null() {
            96
        } else {
            let dpi = GetDeviceCaps(screen, LOGPIXELSX);
            ReleaseDC(std::ptr::null_mut(), screen);
            dpi
        };
        let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };
        let w = ((area.right - area.left) as f32 / scale) as i32;
        let h = ((area.bottom - area.top) as f32 / scale) as i32;
        (w > 0 && h > 0).then_some((w, h))
    }
}

#[cfg(not(windows))]
fn screen_work_area() -> Option<(i32, i32)> {
    None
}

fn make_icon() -> macroquad::miniquad::conf::Icon {
    macroquad::miniquad::conf::Icon {
        small: icon::icon_pixels(16).try_into().expect("16x16 icon"),
        medium: icon::icon_pixels(32).try_into().expect("32x32 icon"),
        big: icon::icon_pixels(64).try_into().expect("64x64 icon"),
    }
}

/// A new game number. Web builds have no system clock, so they use macroquad's.
fn new_seed() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        mobe_capsize::time_seed()
    }
    #[cfg(target_arch = "wasm32")]
    {
        (macroquad::miniquad::date::now() * 1000.0) as u64 % 1_000_000_000
    }
}

fn format_time(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

// ---------------------------------------------------------------------------
// Animation: every card's position before and after a change is compared,
// and anything that moved or turned over slides or flips into place.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Order {
    Normal, // all at once
    Home,   // the same, then every card that can go home: for Auto
    Deal,   // row by row: for dealing a new game
}

struct Anim {
    card: Card, // the card as it ends up
    from: Vec2,
    to: Vec2,
    from_face: bool,
    start: f64,
    dur: f64,
    z: usize,
    /// The pile it goes to (before it goes home, if it does).
    pile: usize,
    /// Whether it crosses the table, rather than shifting within its own column.
    travels: bool,
    /// For a card in a column that is turning over: the height of the column's middle. The
    /// column tips over around it as one piece.
    turn: Option<f32>,
    /// The second part of the way, for a card that then goes home by itself.
    home: Option<Leg>,
}

#[derive(Clone, Copy)]
struct Leg {
    from: Vec2,
    to: Vec2,
    start: f64,
    dur: f64,
    z: usize,
    pile: usize,
}

impl Anim {
    fn done(&self, now: f64) -> bool {
        now >= self.home.map_or(self.start + self.dur, |h| h.start + h.dur)
    }

    /// How high above the table the card is. Of two cards crossing the table, the one that
    /// lands first is lower, so that no card drops through another when it lands.
    fn height(&self, now: f64) -> Height {
        match self.home {
            Some(h) if now >= h.start => (HOMEWARD, h.start + h.dur),
            _ if now < self.start => (UNDEALT, -self.start),
            _ if now >= self.start + self.dur => RESTING, // until it goes home
            _ if self.turn.is_some() => (TURNING, 0.0),
            _ if self.travels => (TRAVELLING, self.start + self.dur),
            _ => (SHIFTING, 0.0),
        }
    }

    /// The pile it belongs to now, and its place there, from the bottom up. Cards about to go
    /// home lie on top of whatever else is in the column.
    fn place(&self, now: f64) -> (usize, (bool, i64)) {
        match self.home {
            Some(h) if now >= h.start => (h.pile, (false, h.z as i64)),
            // Until halfway, a column turning over is still in its old order.
            _ if self.turn.is_some() && now < self.start + self.dur / 2.0 => (self.pile, (false, -(self.z as i64))),
            home => (self.pile, (home.is_some(), self.z as i64)),
        }
    }

    /// While its column turns over: the column's middle, and how much of its width and
    /// height shows (it swells a little as it comes towards you).
    fn tipping(&self, now: f64) -> Option<(f32, Vec2)> {
        let middle = self.turn?;
        let t = ((now - self.start) / self.dur) as f32;
        if !(0.0..1.0).contains(&t) {
            return None;
        }
        let angle = t * t * (3.0 - 2.0 * t) * PI;
        Some((middle, vec2(1.0 + 0.07 * angle.sin(), angle.cos().abs().max(0.004))))
    }

    /// Current position, which face shows, and the sideways squeeze for flipping.
    fn current(&self, now: f64) -> (Vec2, bool, f32) {
        if let Some(h) = self.home.filter(|h| now >= h.start) {
            let t = ((now - h.start) / h.dur).clamp(0.0, 1.0) as f32;
            let eased = t * t * (3.0 - 2.0 * t); // sets off gently and settles gently
            return (h.from + (h.to - h.from) * eased, true, 1.0);
        }
        let t = ((now - self.start) / self.dur).clamp(0.0, 1.0) as f32;
        if self.turn.is_some() {
            // The cards change places halfway, when the column is edge-on.
            return (if t < 0.5 { self.from } else { self.to }, true, 1.0);
        }
        let eased = 1.0 - (1.0 - t).powi(3);
        let pos = self.from + (self.to - self.from) * eased;
        if self.from_face == self.card.face_up {
            (pos, self.card.face_up, 1.0)
        } else {
            let face = if t < 0.5 { self.from_face } else { self.card.face_up };
            (pos, face, (t * PI).cos().abs())
        }
    }
}

/// How high above the table a card is drawn: the kind of movement, then the order within it.
type Height = (u8, f64);
const UNDEALT: u8 = 0;
const RESTING: Height = (1, 0.0);
const SHIFTING: u8 = 2;
const TURNING: u8 = 3;
const TRAVELLING: u8 = 4;
const HOMEWARD: u8 = 5;

/// The cards to draw over the ones lying still, lowest first, with their animations.
///
/// A card is never drawn below one that it will lie on when both are in place: where a card
/// is still on its way, the cards that end up on top of it are lifted along with it, even
/// those that already lie still (which have no animation here).
fn stacking<'a>(placed: &HashMap<Key, Placed>, anims: &'a [Anim], now: f64) -> Vec<(Key, Option<&'a Anim>)> {
    let moving: HashMap<Key, &Anim> = anims.iter().filter(|a| !a.done(now)).map(|a| (a.card.key(), a)).collect();
    if moving.is_empty() {
        return Vec::new();
    }
    let mut cards: Vec<_> = placed
        .iter()
        .map(|(k, p)| match moving.get(k) {
            Some(a) => (a.place(now), a.height(now), *k, Some(*a)),
            None => ((p.pile, (false, p.z as i64)), RESTING, *k, None),
        })
        .collect();
    cards.sort_by_key(|c| c.0);
    let mut below = (usize::MAX, RESTING); // the pile, and the highest card in it so far
    for ((pile, _), height, ..) in &mut cards {
        if below.0 != *pile {
            below = (*pile, RESTING);
        }
        // (Cards still to be dealt aren't near their pile yet.)
        if height.0 != UNDEALT {
            if *height < below.1 {
                *height = below.1;
            }
            below.1 = *height;
        }
    }
    cards.retain(|(_, height, _, anim)| anim.is_some() || *height > RESTING);
    // Cards at the same height stay in the order of their piles.
    cards.sort_by(|x, y| x.1.partial_cmp(&y.1).unwrap_or(std::cmp::Ordering::Equal));
    cards.into_iter().map(|(_, _, k, anim)| (k, anim)).collect()
}

// ---------------------------------------------------------------------------
// The game on screen
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum Button {
    Game,
    Undo,
    Redo,
    Hint,
    Auto,
    Pause,
    Stats,
    Settings,
    Music,
    Sound,
    Help,
}

const BUTTONS: [Button; 11] = [
    Button::Game,
    Button::Undo,
    Button::Redo,
    Button::Hint,
    Button::Auto,
    Button::Pause,
    Button::Stats,
    Button::Settings,
    Button::Music,
    Button::Sound,
    Button::Help,
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Panel {
    None,
    Game,
    Settings,
    Stats,
    Rules,
    /// The first time the game is opened.
    Welcome,
    /// "Leave this game?", before another one replaces it.
    Leave,
    /// Play a deal by its number.
    Number,
    /// The daily challenges of a month.
    Calendar,
    /// Looking back over the game.
    Review,
    /// The game's version, and updating it.
    Updates,
}

/// A game to start.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Next {
    /// A new deal of the chosen deck and level.
    Deal,
    /// The same, after choosing another deck or level.
    Deck(Deck),
    Level(Level),
    Daily(u32),
    Number(Deck, u64),
    /// The guided first game.
    Lesson,
}

/// Cards the player has picked up with the mouse.
struct Drag {
    pile: usize,
    start: usize,
    cards: Vec<Card>,
    grab: Vec2,  // where on the card the mouse grabbed it
    begin: Vec2, // mouse position when the button went down
    moved: bool, // false while it's still just a click
    lift: f32,   // how far above the finger the card is held, so that it can be seen
}

impl Drag {
    /// The top-left corner of the first card, for the mouse or finger at `m`.
    fn held_at(&self, m: Vec2) -> Vec2 {
        m - self.grab - vec2(0.0, self.lift)
    }
}

/// What the solver found about whether a position can be won, shown in the header.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Outlook {
    Winnable,
    /// The solver looked at every position that can be reached: there is no win.
    NoWin,
    /// Too big a search to finish (not seen in practice).
    Unclear,
}

impl Outlook {
    fn label(self) -> &'static str {
        match self {
            Outlook::Winnable => "Winnable",
            Outlook::NoWin => "Can't be won",
            Outlook::Unclear => "Can't tell",
        }
    }

    fn colour(self) -> Color {
        match self {
            Outlook::Winnable => Color::new(0.55, 0.86, 0.60, 1.0),
            Outlook::NoWin => Color::new(0.96, 0.72, 0.36, 1.0),
            Outlook::Unclear => TEXT_SOFT,
        }
    }
}

/// A hint search running in the background.
struct Planner {
    /// The exact layout the search started from.
    layout: u64,
    rx: std::sync::mpsc::Receiver<solver::Search>,
    /// Tells the search to stop: its position is no longer on the table.
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Drop for Planner {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// A deal being looked for in the background.
struct Pending {
    deck: Deck,
    daily: Option<u32>,
    /// Its number was given, so it may be a deal that can't be won.
    chosen: bool,
    rx: std::sync::mpsc::Receiver<(u64, Option<u8>)>, // the deal's number and its par
}

pub struct App {
    settings: Settings,
    stats: Stats,
    game: Capsize,
    initial: Capsize, // the deal as it started, for "Restart"
    history: Vec<Capsize>,
    redo: Vec<Capsize>,
    seed: u64,
    par: Option<u8>,              // the fewest flips that win this deal (None: it can't be won)
    boats: [f32; FLIPS as usize], // how far over each boat is: 0 afloat, 1 capsized
    turning: Option<usize>,       // the column being turned over by the current change
    daily: Option<u32>,           // the date, when this is a daily challenge
    late: bool,                   // ... started after its own day
    lesson: bool,                 // the guided first game
    hints: u32,                   // hints shown in this game
    drag: Option<Drag>,
    anims: Vec<Anim>,
    cascade: CascadeState,
    effects: Vec<(f64, Effect)>,
    /// Sounds and sparkles for cards still on their way home, each with its card.
    home_effects: Vec<(f64, Effect, Key)>,
    /// The cards the current change sends home, in order, and where every card is before
    /// they go.
    homing: Option<(HashMap<Key, Placed>, Vec<Key>)>,
    particles: Particles,
    message: String,
    message_at: f64,
    started_at: Option<f64>, // the clock starts with the first move
    won_at: Option<f64>,
    paused_at: Option<f64>,
    paused_total: f64,
    last_input: f64,
    last_mouse: Vec2,
    counted: bool,   // this game has been counted as played
    perfected: bool, // ... as a perfect game
    recorded: bool,  // this game's result is in the statistics
    hint: Option<(GMove, f64)>,
    /// The solver's winning line, kept so that hint after hint follows one plan.
    plan: Option<solver::Plan>,
    planner: Option<Planner>,
    /// What the solver found for each position seen this game (by exact layout), so
    /// undoing shows the answer again at once.
    outlooks: HashMap<u64, Outlook>,
    /// A move made from a winnable position, waiting for the check of where it led:
    /// the exact layout it led to, and how many moves were in the history then.
    losing_check: Option<(u64, usize)>,
    /// When the Undo button's warning began: a move lost the win.
    undo_alert: Option<f64>,
    /// The last answer shown, kept (dimmed) while the next position is being checked.
    last_outlook: std::cell::Cell<Option<Outlook>>,
    /// The player asked for a hint that is waiting on the background search.
    hint_waiting: bool,
    stuck: bool,
    panel: Panel,
    guide: guide::Guide,
    confirm_reset: bool,
    slider: Option<Action>,
    /// The game to start if the player agrees to leave this one.
    next: Option<Next>,
    number: String, // the deal number being typed
    number_deck: Deck,
    month: u32, // the month shown in the calendar, as its first day
    review: Option<review::Report>,
    viewer: Option<review::Viewer>,
    focus: Option<(usize, usize)>,    // keyboard: the pile and card in focus
    selected: Option<(usize, usize)>, // keyboard: cards picked up
    keyboard: bool,                   // show the keyboard focus
    sound_working: bool,
    sound_status: String,
    pending: Option<Pending>,
    updates: Updates,
    touched: bool, // the player has pressed something since the game was opened
}

impl App {
    fn new(b: &Board, seed: Option<u64>) -> App {
        let (settings, stats) = settings::load();
        let game = Capsize::new(settings.deck, 1);
        let first_time = settings::first_time();
        let mut app = App {
            number_deck: settings.deck,
            settings,
            stats,
            initial: game.clone(),
            game,
            history: Vec::new(),
            redo: Vec::new(),
            seed: 0,
            par: None,
            boats: [0.0; FLIPS as usize],
            turning: None,
            daily: None,
            late: false,
            lesson: false,
            hints: 0,
            drag: None,
            anims: Vec::new(),
            cascade: CascadeState::NotStarted,
            effects: Vec::new(),
            home_effects: Vec::new(),
            homing: None,
            particles: Particles::new(new_seed()),
            message: String::new(),
            message_at: -100.0,
            started_at: None,
            won_at: None,
            paused_at: None,
            paused_total: 0.0,
            last_input: 0.0,
            last_mouse: Vec2::default(),
            counted: false,
            recorded: false,
            perfected: false,
            hint: None,
            plan: None,
            planner: None,
            outlooks: HashMap::new(),
            losing_check: None,
            undo_alert: None,
            last_outlook: std::cell::Cell::new(None),
            hint_waiting: false,
            stuck: false,
            panel: Panel::None,
            guide: guide::Guide::new(),
            confirm_reset: false,
            slider: None,
            next: None,
            number: String::new(),
            month: settings::month_start(settings::today()),
            review: None,
            viewer: None,
            focus: None,
            selected: None,
            keyboard: false,
            sound_working: true,
            sound_status: String::new(),
            pending: None,
            updates: Updates::new(),
            touched: false,
        };
        if let Some(seed) = seed {
            app.start(b, Next::Number(app.settings.deck, seed));
        } else if first_time {
            app.start(b, Next::Lesson);
            app.panel = Panel::Welcome;
        } else if !app.resume(b) {
            app.start(b, Next::Deal);
        }
        app
    }

    fn style(&self) -> Style {
        Style {
            theme: Theme::new(self.settings.table),
            back: self.settings.back,
            four_colour: self.settings.four_colour,
            large_text: self.settings.large_text,
            card_style: self.settings.card_style,
        }
    }

    fn say(&mut self, text: impl Into<String>) {
        self.message = text.into();
        self.message_at = get_time();
    }

    /// Play a sound now.
    fn sfx(&mut self, sfx: Sfx, volume: f32) {
        self.effects.push((get_time(), Effect::Sound(sfx, volume)));
    }

    fn save_settings(&self) {
        settings::save(&self.settings, &self.stats);
    }

    /// Seconds played so far (frozen while paused, and once the game is won).
    fn elapsed(&self) -> u64 {
        match self.started_at {
            Some(start) => {
                let end = self.won_at.or(self.paused_at).unwrap_or_else(get_time);
                (end - start - self.paused_total).max(0.0) as u64
            }
            None => 0,
        }
    }

    // ----- Starting, saving and resuming games -------------------------------

    /// Start another game, but ask first if that would throw away one in progress.
    fn ask_to_start(&mut self, b: &Board, next: Next) {
        if self.in_progress() {
            self.next = Some(next);
            self.panel = Panel::Leave;
        } else {
            self.start(b, next);
        }
    }

    /// Whether there is something to lose: moves made, or a game that would count as lost.
    fn in_progress(&self) -> bool {
        !self.lesson && !self.game.is_won() && (self.game.moves() > 0 || self.at_stake())
    }

    /// Whether leaving this game now counts as a loss.
    fn at_stake(&self) -> bool {
        self.counted && !self.recorded
    }

    /// Start a game. Its deal is looked for in the background.
    fn start(&mut self, b: &Board, next: Next) {
        self.record_abandoned();
        self.panel = Panel::None;
        self.next = None;
        match next {
            Next::Deck(d) => self.settings.deck = d,
            Next::Level(l) => self.settings.level = l,
            // The daily challenge is always for real.
            Next::Daily(_) => self.settings.practice = false,
            Next::Lesson => {
                self.lay_out(b, Capsize::lesson(), 0, None, None, true);
                return;
            }
            Next::Deal | Next::Number(..) => {}
        }
        self.save_settings();
        let (level, first) = (self.settings.level, new_seed());
        let (deck, daily) = match next {
            Next::Daily(date) => (Deck::Short, Some(date)), // always the short deck
            Next::Number(deck, _) => (deck, None),
            _ => (self.settings.deck, None),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(match next {
                Next::Daily(date) => solver::daily_deal(date),
                Next::Number(deck, seed) => (seed, solver::par(&Capsize::new(deck, seed))),
                _ => solver::find_deal(deck, level, first),
            });
        });
        self.pending = Some(Pending { deck, daily, chosen: matches!(next, Next::Number(..)), rx });
    }

    fn deal(&mut self, b: &Board, deck: Deck, seed: u64, par: Option<u8>, daily: Option<u32>) {
        let mut game = Capsize::new(deck, seed);
        game.set_practice(self.settings.practice);
        self.lay_out(b, game, seed, par, daily, false);
    }

    /// Put a new game on the table.
    fn lay_out(&mut self, b: &Board, game: Capsize, seed: u64, par: Option<u8>, daily: Option<u32>, lesson: bool) {
        self.plan = None;
        self.planner = None;
        self.hint_waiting = false;
        self.outlooks.clear();
        self.last_outlook.set(None);
        self.losing_check = None;
        self.undo_alert = None;
        self.pending = None;
        self.seed = seed;
        self.par = par;
        self.daily = daily;
        self.late = daily.is_some_and(|d| d != settings::today());
        self.lesson = lesson;
        self.hints = 0;
        self.review = None;
        self.viewer = None;
        self.game = game;
        if self.settings.auto_move {
            let b = Board::new(b.font, &self.game, self.style());
            self.send_home(&b);
        }
        self.initial = self.game.clone();
        self.anims.clear();
        self.history.clear();
        self.redo.clear();
        self.drag = None;
        self.cascade = CascadeState::NotStarted;
        self.started_at = None;
        self.won_at = None;
        self.paused_at = None;
        self.paused_total = 0.0;
        self.counted = false;
        self.recorded = false;
        self.perfected = false;
        self.hint = None;
        self.stuck = false;
        self.focus = None;
        self.selected = None;
        self.particles.clear();
        // Deal animation: every card flies in face down from below the window.
        let b = Board::new(b.font, &self.game, self.style());
        let after = b.placements(&self.game);
        let before = dealt_from_below(&b, &after);
        self.start_anims(&before, &b, Order::Deal, DEAL_STAGGER, Fx::Deal);
        self.save_current();
    }

    /// Save the game in progress, so it can be picked up next time.
    fn save_current(&self) {
        if self.game.is_won() {
            settings::clear_game();
            return;
        }
        let saved = SavedGame {
            game: self.game.clone(),
            initial: self.initial.clone(),
            history: self.history.clone(),
            redo: self.redo.clone(),
            seed: self.seed,
            elapsed: self.elapsed(),
            counted: self.counted,
            recorded: self.recorded,
            perfected: self.perfected,
            hints: self.hints,
            daily: self.daily,
            late: self.late,
            lesson: self.lesson,
        };
        settings::save_game(&saved.to_text());
    }

    /// Pick up the game from last time, if there is one.
    fn resume(&mut self, b: &Board) -> bool {
        let Some(saved) = settings::load_game().and_then(|text| SavedGame::from_text(&text)) else { return false };
        if saved.game.is_won() {
            return false;
        }
        self.par = if saved.lesson { None } else { solver::par(&saved.initial) };
        self.started_at = (saved.game.moves() > 0 || saved.elapsed > 0).then(|| get_time() - saved.elapsed as f64);
        SavedGame {
            game: self.game,
            initial: self.initial,
            history: self.history,
            redo: self.redo,
            seed: self.seed,
            elapsed: _,
            counted: self.counted,
            recorded: self.recorded,
            perfected: self.perfected,
            hints: self.hints,
            daily: self.daily,
            late: self.late,
            lesson: self.lesson,
        } = saved;
        self.stuck = self.game.is_stuck();
        let b = Board::new(b.font, &self.game, self.style());
        let placed = b.placements(&self.game);
        let before = dealt_from_below(&b, &placed);
        self.start_anims(&before, &b, Order::Deal, DEAL_STAGGER * 0.5, Fx::Deal);
        self.say("Welcome back: your last game is just as you left it.");
        true
    }

    /// A game that was started but not won counts as a loss.
    fn record_abandoned(&mut self) {
        if self.at_stake() {
            self.stats.game(self.game.deck()).streak = 0;
            self.save_settings();
        }
    }

    /// This game counts as played, from the first move on.
    fn count_as_played(&mut self) {
        self.counted = true;
        let par = self.par;
        let g = self.stats.game(self.game.deck());
        g.played += 1;
        if let Some(level) = g.level(par) {
            level.played += 1;
        }
    }

    fn record_win(&mut self) {
        if self.game.practice() || self.lesson {
            return;
        }
        if self.recorded {
            // Played again after a win: only a first perfect game is news.
            if self.perfect() && !self.perfected {
                self.perfected = true;
                self.stats.game(self.game.deck()).perfect += 1;
                self.save_settings();
            }
            return;
        }
        self.recorded = true;
        let secs = self.elapsed() as u32;
        let v = self.game.deck();
        let moves = self.game.moves();
        if !self.counted {
            self.count_as_played();
        }
        self.perfected = self.perfect();
        let (perfect, no_hints, par) = (self.perfected as u32, (self.hints == 0) as u32, self.par);
        let g = self.stats.game(v);
        g.won += 1;
        g.streak += 1;
        g.best_streak = g.best_streak.max(g.streak);
        g.best_time = Some(g.best_time.map_or(secs, |b| b.min(secs)));
        g.best_moves = Some(g.best_moves.map_or(moves, |b| b.min(moves)));
        g.perfect += perfect;
        g.no_hints += no_hints;
        if let Some(level) = g.level(par) {
            level.won += 1;
        }
        if let Some(date) = self.daily {
            self.stats.win_daily(date, self.late);
        }
        self.save_settings();
        settings::clear_game();
    }

    /// Won with as few flips as this deal allows.
    fn perfect(&self) -> bool {
        self.game.is_won() && !self.game.practice() && self.par.is_some_and(|par| self.game.flips_used() <= par as u32)
    }

    /// Bookkeeping after any change to the game.
    fn after_change(&mut self) {
        self.hint = None;
        if self.game.moves() > 0 {
            if self.started_at.is_none() {
                self.started_at = Some(get_time());
            }
            if !self.counted && !self.game.practice() && !self.lesson {
                self.count_as_played();
                self.save_settings();
            }
        }
        // The keyboard focus stays on the front card of its column.
        if let Some((pile, card)) = &mut self.focus {
            *card = self.game.piles().get(*pile).map_or(0, |p| p.len().saturating_sub(1));
        }
        self.stuck = self.game.is_stuck();
        self.save_current();
    }

    // ----- Changing the game, with animation -------------------------------

    /// Where each card is drawn right now, including cards in mid-animation.
    fn visual_placements(&self, b: &Board) -> HashMap<Key, Placed> {
        let mut map = b.placements(&self.game);
        let now = get_time();
        for a in &self.anims {
            if !a.done(now) {
                let (pos, face_up, _) = a.current(now);
                if let Some(p) = map.get_mut(&a.card.key()) {
                    p.pos = pos;
                    p.face_up = face_up;
                }
            }
        }
        map
    }

    /// Send home every card that can go, and note them for the animation: they go one by
    /// one, once the rest of the change is done.
    fn send_home(&mut self, b: &Board) {
        let places = b.placements(&self.game);
        let mut keys = Vec::new();
        while let Some(m) = self.game.auto_move() {
            if let GMove::Cards { from, start, .. } = m {
                keys.push(self.game.piles()[from][start].key());
            }
            if self.game.apply(m).is_err() {
                break;
            }
        }
        self.homing = (!keys.is_empty()).then_some((places, keys));
    }

    /// Animate every card from where it was (`before`) to where it is now,
    /// and plan the sounds and particles that go with each card landing.
    fn start_anims(&mut self, before: &HashMap<Key, Placed>, b: &Board, order: Order, stagger: f64, fx: Fx) {
        let now = get_time();
        let speed = self.settings.animations.speed();
        let minimal = self.settings.animations == Animations::Minimal;
        let fx = if minimal && fx == Fx::Full { Fx::Quiet } else { fx };
        let after = b.placements(&self.game);
        // The full deck deals a little faster, so no deal takes more than ~1.4 s.
        let stagger = if matches!(order, Order::Deal) { stagger.min(1.4 / after.len().max(1) as f64) } else { stagger };
        let stagger = if minimal { stagger * 0.15 } else { stagger * speed };
        // Cards still on their way home from earlier moves carry on.
        self.anims.retain(|a| {
            let k = a.card.key();
            let there = |h: Leg| after.get(&k).is_some_and(|p| (p.pos - h.to).length() < 0.5);
            !a.done(now) && a.home.is_some_and(there)
        });
        let going: HashSet<Key> = self.anims.iter().map(|a| a.card.key()).collect();
        self.home_effects.retain(|(_, _, k)| going.contains(k));
        // Cards going home now first go where the rest of the change puts them.
        let (places, homing) = self.homing.take().unwrap_or_default();
        let mut changed: Vec<(Key, Placed, Placed)> = after
            .iter()
            .filter(|(k, _)| !going.contains(k))
            .filter_map(|(k, a)| {
                let p = before.get(k)?;
                if homing.contains(k) {
                    return Some((*k, *p, *places.get(k)?));
                }
                let moved = (p.pos - a.pos).length() > 0.5;
                (moved || p.face_up != a.face_up).then_some((*k, *p, *a))
            })
            .collect();
        match order {
            Order::Normal | Order::Home => changed.sort_by_key(|c| c.2.z),
            Order::Deal => changed.sort_by(|x, y| {
                (x.2.pos.y, x.2.pos.x).partial_cmp(&(y.2.pos.y, y.2.pos.x)).unwrap_or(std::cmp::Ordering::Equal)
            }),
        }
        // A column turning over moves as one piece, its middle card included.
        let turning = self.turning.take();
        let turns = |p: &Placed, a: &Placed| turning == Some(a.pile) && p.pile == a.pile;
        if let Some(pile) = turning {
            for (k, a) in after.iter().filter(|(_, a)| a.pile == pile) {
                if let Some(p) = before.get(k).filter(|p| p.pile == pile) {
                    if !changed.iter().any(|c| c.0 == *k) {
                        changed.push((*k, *p, *a));
                    }
                }
            }
        }
        let ends = changed.iter().filter(|(_, p, a)| turns(p, a)).map(|(_, _, a)| a.pos.y);
        let (top, bottom) = ends.fold((f32::MAX, f32::MIN), |(lo, hi), y| (lo.min(y), hi.max(y + b.ch)));
        // Cards that move together take equally long, so that they arrive as one piece. So do
        // all the cards of a deal, so that they land in the order they set off.
        let dealt = matches!(order, Order::Deal);
        let group = |p: &Placed, a: &Placed| if dealt { (0, 0) } else { (p.pile, a.pile) };
        let travels = |p: &Placed, a: &Placed| dealt || p.pile != a.pile || (p.pos.x - a.pos.x).abs() > 0.5;
        let mut longest: HashMap<(usize, usize), f32> = HashMap::new();
        for (_, p, a) in changed.iter().filter(|(_, p, a)| travels(p, a)) {
            let way = longest.entry(group(p, a)).or_default();
            *way = way.max((p.pos - a.pos).length());
        }
        self.effects.retain(|(at, _)| *at <= now); // cancel what earlier animations had planned
        let mut landings: HashMap<i32, (usize, Area, f64)> = HashMap::new();
        let mut thud = false; // a column turning over lands with one sound
        let mut settled = now; // when the last card of the change itself is in place
        for (i, (k, p, a)) in changed.into_iter().enumerate() {
            let way = (p.pos - a.pos).length();
            let moved = way > 0.5;
            let turns = turns(&p, &a);
            let travels = travels(&p, &a);
            let pace = if travels { longest[&group(&p, &a)] } else { way };
            let start = now + stagger * i as f64;
            let dur = if turns && minimal {
                0.01
            } else if turns {
                TURN_TIME * speed
            } else if moved {
                (MOVE_TIME + MOVE_TIME_PER_CARD * (pace / b.cw) as f64).min(MOVE_TIME_MOST) * speed
            } else if minimal || p.face_up == a.face_up {
                0.01
            } else {
                FLIP_TIME * speed
            };
            let end = start + dur;
            if moved || turns {
                settled = settled.max(end);
            }
            let area = b.card_at(a.pos);
            match fx {
                Fx::Deal => {
                    if moved {
                        self.effects.push((end, Effect::Sound(Sfx::Deal, 0.7)));
                    }
                }
                Fx::Full | Fx::Quiet => {
                    if moved {
                        match a.kind {
                            PileKind::Foundation => {
                                self.effects.push((end, Effect::Sound(Sfx::Chime(k.1), 0.9)));
                                if fx == Fx::Full {
                                    self.effects.push((end, Effect::Sparkle(area)));
                                }
                            }
                            PileKind::Tableau => {
                                if !(turns && std::mem::replace(&mut thud, true)) {
                                    self.effects.push((end, Effect::Sound(Sfx::Place, 0.9)));
                                }
                                let landing = landings.entry(a.pos.x as i32).or_insert((a.z, area, end));
                                if a.z >= landing.0 {
                                    *landing = (a.z, area, end);
                                }
                            }
                        }
                    }
                }
            }
            self.anims.push(Anim {
                card: Card { face_up: a.face_up, ..card_of(&self.game, k) },
                from: p.pos,
                to: a.pos,
                from_face: p.face_up,
                start,
                dur,
                z: a.z,
                pile: a.pile,
                travels,
                turn: turns.then_some((top + bottom) / 2.0),
                home: None,
            });
        }
        // Then the cards going home, one by one, after any that are still on their way.
        let last = self.anims.iter().filter_map(|a| Some(a.home?.start + HOME_GAP_LEAST * speed)).fold(now, f64::max);
        let ready = if turning.is_some() { settled } else { now + (settled - now) * HOME_START };
        let mut start = last.max(ready);
        let mut gap = HOME_GAP;
        for k in homing {
            let (Some(to), Some(anim)) = (after.get(&k), self.anims.iter_mut().find(|a| a.card.key() == k)) else {
                continue;
            };
            let dur = HOME_TIME * speed;
            let from = if anim.turn.is_some() { anim.to } else { anim.current(start).0 };
            anim.home = Some(Leg { from, to: to.pos, start, dur, z: to.z, pile: to.pile });
            self.home_effects.push((start + dur * 0.9, Effect::Sound(Sfx::Chime(k.1), 0.9), k));
            if !minimal {
                self.home_effects.push((start + dur * 0.95, Effect::Sparkle(b.card_at(to.pos)), k));
            }
            start += gap * speed;
            gap = (gap * HOME_QUICKEN).max(HOME_GAP_LEAST);
        }
        if fx == Fx::Full {
            for (_, area, end) in landings.into_values() {
                self.effects.push((end, Effect::Dust(area)));
            }
        }
    }

    /// Try a change to the game. If it works, keep it for undo; if not, show why.
    /// `held` gives cards the player was dragging, so they slide from where they were dropped.
    fn perform(
        &mut self,
        b: &Board,
        order: Order,
        stagger: f64,
        change: impl FnOnce(&mut Capsize) -> Result<(), String>,
        held: Option<(&[Card], Vec2)>,
    ) -> bool {
        let mut before = self.visual_placements(b);
        if let Some((cards, pos)) = held {
            for (i, c) in cards.iter().enumerate() {
                if let Some(p) = before.get_mut(&c.key()) {
                    p.pos = pos + vec2(0.0, i as f32 * b.step());
                }
            }
        }
        let snapshot = self.game.clone();
        let was_winnable = self.shows_outlook() && self.outlook() == Some(Outlook::Winnable);
        let mut changed = change(&mut self.game);
        if self.lesson && changed.is_ok() && !snapshot.lesson_allows(&self.game) {
            self.game = snapshot.clone();
            changed = Err("That works in a real game. For now, follow the yellow outline.".into());
        }
        let ok = match changed {
            Ok(()) => {
                if self.settings.auto_move || self.lesson || matches!(order, Order::Home) {
                    self.send_home(b);
                }
                self.history.push(snapshot);
                self.redo.clear();
                self.after_change();
                // Was the win thrown away? The check of the new position will tell.
                self.losing_check = was_winnable.then(|| (self.game.layout_key(), self.history.len()));
                true
            }
            Err(e) => {
                self.turning = None;
                if !e.is_empty() {
                    self.sfx(Sfx::Bonk, 0.8);
                }
                self.say(e);
                false
            }
        };
        // A card that slides back after a refused move gets sound but no dust.
        self.start_anims(&before, b, order, stagger, if ok { Fx::Full } else { Fx::Quiet });
        ok
    }

    fn undo(&mut self, b: &Board) {
        self.undo_alert = None;
        self.losing_check = None;
        self.message.clear();
        let before = self.visual_placements(b);
        match self.history.pop() {
            Some(previous) => {
                self.turning = turned_between(&previous, &self.game);
                self.redo.push(std::mem::replace(&mut self.game, previous));
                self.after_change();
                self.sfx(Sfx::Draw, 0.6);
                self.start_anims(&before, b, Order::Normal, 0.0, Fx::Quiet);
            }
            None => {
                self.sfx(Sfx::Bonk, 0.8);
                self.say("Nothing to undo.");
            }
        }
    }

    fn redo_move(&mut self, b: &Board) {
        self.losing_check = None;
        let before = self.visual_placements(b);
        match self.redo.pop() {
            Some(next) => {
                self.turning = turned_between(&self.game, &next);
                self.history.push(std::mem::replace(&mut self.game, next));
                self.after_change();
                self.sfx(Sfx::Draw, 0.6);
                self.start_anims(&before, b, Order::Normal, 0.0, Fx::Quiet);
            }
            None => {
                self.sfx(Sfx::Bonk, 0.8);
                self.say("Nothing to redo.");
            }
        }
    }

    /// Go back to the start of this deal (can be undone).
    fn restart(&mut self, b: &Board) {
        self.panel = Panel::None;
        self.undo_alert = None;
        self.losing_check = None;
        if self.game.moves() == 0 && self.history.is_empty() {
            self.say("This deal hasn't been played yet.");
            return;
        }
        let before = self.visual_placements(b);
        let mut start = self.initial.clone();
        start.set_practice(self.settings.practice && !self.lesson);
        self.history.push(std::mem::replace(&mut self.game, start));
        self.redo.clear();
        if self.won_at.take().is_some() {
            // Another go after a win starts the clock again.
            self.started_at = None;
            self.paused_total = 0.0;
            self.hints = 0;
        }
        self.cascade = CascadeState::NotStarted;
        self.after_change();
        self.sfx(Sfx::Draw, 0.8);
        self.start_anims(&before, b, Order::Normal, 0.0, Fx::Quiet);
        self.say("Back to the start of this deal. Undo brings your moves back.");
    }

    fn auto(&mut self, b: &Board) {
        self.perform(
            b,
            Order::Home,
            0.0,
            |g| match g.auto_move() {
                None => Err("Nothing can go to the foundations right now.".into()),
                Some(_) => Ok(()),
            },
            None,
        );
    }

    /// Turn a column over. One of the boats goes with it.
    fn flip(&mut self, b: &Board, pile: usize) {
        self.turning = Some(pile);
        if self.perform(b, Order::Normal, 0.0, |g| g.apply(GMove::Flip { pile }), None) {
            self.sfx(Sfx::Draw, 0.9);
            self.sfx(Sfx::Flip, 0.8);
            let boat = if self.game.practice() {
                // Unlimited flips: the boats take turns, and each rolls right round.
                let boat = (self.game.flips_used() as usize + 3) % 4;
                self.boats[boat] = -2.0;
                boat
            } else {
                self.game.flips_left() as usize
            };
            let at = boat_spot(&b.harbour_area(), boat, FLIPS as usize);
            self.effects.push((get_time() + CAPSIZE_TIME as f64 * 0.45, Effect::Splash(at)));
        }
    }

    /// Turn practice mode on or off. Turned on, it applies to the game in progress too (and
    /// Undo can take that back); turned off, to the next deal or restart.
    fn set_practice(&mut self, on: bool) {
        self.settings.practice = on;
        self.save_settings();
        if self.game.is_won() || self.game.practice() == on || self.lesson {
            self.say(if on { "Practice mode on." } else { "Practice mode off." });
        } else if self.game.moves() == 0 {
            // Nothing played yet: simply switch this deal over.
            self.game.set_practice(on);
            self.initial.set_practice(on);
            self.history.clear();
            self.redo.clear();
            self.after_change();
            self.say(if on { "Practice mode: flip as often as you like." } else { "Back to four flips." });
        } else if on {
            self.undo_alert = None;
            self.losing_check = None;
            self.history.push(self.game.clone());
            self.redo.clear();
            self.game.set_practice(true);
            self.after_change();
            self.say("Practice mode: flip as often as you like. This game won't count as a win.");
        } else {
            self.say("Four flips again from the next deal, or when you restart this one.");
        }
    }

    /// Tip the boats over, or bring them upright, to match the flips left.
    fn move_boats(&mut self) {
        let still = self.settings.animations == Animations::Minimal;
        let step = if still { 2.0 } else { get_frame_time() / CAPSIZE_TIME };
        for (i, tilt) in self.boats.iter_mut().enumerate() {
            let target: f32 = if i < self.game.flips_left() as usize { 0.0 } else { 1.0 };
            *tilt += (target - *tilt).clamp(-step, step);
        }
    }

    fn show_hint(&mut self) {
        if self.game.is_won() || self.lesson {
            return; // the guided game always shows the next move
        }
        match self.outlook() {
            Some(Outlook::NoWin) => {
                self.sfx(Sfx::Bonk, 0.8);
                self.say(match self.undos_to_a_win() {
                    Some(1) => "This can't be won any more. Undo once to go back to where it could.".to_string(),
                    Some(n) => format!("This can't be won any more. Undo {n} times to go back to where it could."),
                    // The moves up to here weren't kept, but the deal itself was fine.
                    None if solver::winnable(&self.initial) => {
                        "This can't be won any more. Restart the deal (under Game) to try again.".to_string()
                    }
                    None if self.game.practice() => "This can't be won, even with unlimited flips.".to_string(),
                    None => {
                        "This deal can't be won with four flips. Practice mode (under Game) has no limit.".to_string()
                    }
                });
            }
            Some(Outlook::Unclear) => self.say("The solver couldn't settle this position."),
            _ => match self.plan.as_ref().and_then(|p| p.next(&self.game)) {
                Some(m) => {
                    let shown = |(old, at): &(GMove, f64)| *old == m && get_time() - at < HINT_TIME;
                    if !self.hint.as_ref().is_some_and(shown) {
                        self.hints += 1; // asking again while it still shows doesn't count
                        self.save_current();
                    }
                    self.hint = Some((m, get_time()));
                    self.sfx(Sfx::Hint, 0.9);
                    self.message.clear();
                    if let GMove::Flip { .. } = m {
                        self.say("Turn this column over.");
                    }
                }
                // Look for a winning line without freezing the window; the hint follows.
                None => {
                    self.start_planner();
                    self.hint_waiting = true;
                }
            },
        }
    }

    /// How many Undos lead back to a position that can be won.
    fn undos_to_a_win(&self) -> Option<usize> {
        self.history.iter().rev().position(solver::winnable).map(|i| i + 1)
    }

    /// Search for a winning line from the current position in the background, unless
    /// that search is already running.
    fn start_planner(&mut self) {
        let layout = self.game.layout_key();
        if self.planner.as_ref().is_some_and(|p| p.layout == layout) {
            return;
        }
        // Any search for an earlier position stops when its planner is replaced.
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let game = self.game.clone();
        let stopped = stop.clone();
        std::thread::spawn(move || {
            let _ = tx.send(solver::Plan::search_until(&game, &stopped));
        });
        self.planner = Some(Planner { layout, rx, stop });
    }

    /// Collect a finished search: record whether the position can be won, keep its plan,
    /// and give the hint if the player is waiting for it.
    fn check_planner(&mut self) {
        let Some(p) = &self.planner else { return };
        let Ok(result) = p.rx.try_recv() else { return };
        let layout = p.layout;
        self.planner = None;
        let (outlook, plan) = match result {
            solver::Search::Win(plan) => (Outlook::Winnable, Some(plan)),
            solver::Search::NoWin => (Outlook::NoWin, None),
            solver::Search::GaveUp => (Outlook::Unclear, None),
        };
        self.outlooks.insert(layout, outlook);
        if plan.is_some() && layout == self.game.layout_key() {
            self.plan = plan;
        }
        if std::mem::take(&mut self.hint_waiting) {
            self.show_hint(); // looks again if the cards have moved since
        }
    }

    /// Whether the current position can be won: None while it's still being checked.
    fn outlook(&self) -> Option<Outlook> {
        // Still on the solver's winning line: no need to look again.
        if self.plan.as_ref().is_some_and(|p| p.next(&self.game).is_some()) {
            return Some(Outlook::Winnable);
        }
        self.outlooks.get(&self.game.layout_key()).copied()
    }

    /// Whether the header shows if the game can be won (until it's won).
    fn shows_outlook(&self) -> bool {
        self.settings.show_winnable && !self.game.is_won() && self.viewer.is_none()
    }

    /// Keep a check running for the current position until its answer is known.
    fn keep_checking(&mut self) {
        if self.shows_outlook() && self.outlook().is_none() {
            self.start_planner();
        }
    }

    /// Once the check of a move from a winnable position is in: if there's no win, that
    /// move lost the game, and the Undo button lights up.
    fn check_for_losing_move(&mut self) {
        let Some((layout, moves)) = self.losing_check else { return };
        let here = self.game.layout_key();
        let outlook = if here == layout { self.outlook() } else { self.outlooks.get(&layout).copied() };
        match outlook {
            Some(Outlook::NoWin) => {
                self.losing_check = None;
                // Undoing back past the move cancels the check, so it's still in the history.
                let undos = self.history.len() + 1 - moves;
                self.undo_alert = Some(get_time());
                self.say(match undos {
                    1 => "The win is gone after that move. Undo takes it back.".to_string(),
                    n => format!("The win went {n} moves ago. Undo {n} times to go back."),
                });
            }
            Some(_) => self.losing_check = None,
            // Still checking, unless the player has moved on and its check was dropped.
            None if here != layout && self.planner.as_ref().is_none_or(|p| p.layout != layout) => {
                self.losing_check = None
            }
            None => {}
        }
    }

    /// Sparks flying off the Undo button's border while it's warning.
    fn undo_alert_sparks(&mut self, b: &Board) {
        let Some(start) = self.undo_alert else { return };
        let t = get_time() - start;
        if t > UNDO_ALERT_TIME {
            self.undo_alert = None;
            return;
        }
        if self.settings.animations == Animations::Minimal {
            return;
        }
        let Some((_, area, _)) = self.buttons(b).into_iter().find(|(button, _, _)| *button == Button::Undo) else {
            return;
        };
        let centre = vec2(area.x + area.w / 2.0, area.y + area.h / 2.0);
        // About 40 a second, thinning out towards the end.
        let rate = 40.0 * (1.0 - t / UNDO_ALERT_TIME) as f32;
        let count = (rate * get_frame_time() + self.particles.range(0.0, 1.0)).floor() as usize;
        for _ in 0..count {
            let s = self.particles.range(0.0, 1.0);
            let pos = around_rounded_rect(&area, 6.0 * b.ui, s);
            let out = pos - centre;
            let speed = self.particles.range(60.0, 160.0) * b.ui;
            let vel = out * (speed / out.length().max(1.0));
            self.particles.spark(pos, vel, hue_colour(s - t as f32 * 0.7), b.ui);
        }
    }

    /// A click on a card: send it to the best place it can go.
    fn quick_move(&mut self, b: &Board, pile: usize, start: usize) {
        let targets = self.game.quick_targets(pile, start);
        self.perform(
            b,
            Order::Normal,
            0.0,
            move |g| {
                for to in targets {
                    // A refused move leaves the game unchanged, so just try the next one.
                    if g.apply(GMove::Cards { from: pile, start, to }).is_ok() {
                        return Ok(());
                    }
                }
                Err("That card has nowhere to go right now.".into())
            },
            None,
        );
    }

    fn toggle_pause(&mut self) {
        let now = get_time();
        match self.paused_at.take() {
            Some(at) => self.paused_total += now - at,
            None if self.won_at.is_none() => self.paused_at = Some(now),
            None => {}
        }
    }

    /// Open the "How to play" page, at the top.
    pub fn open_guide(&mut self) {
        self.guide.open();
        self.panel = Panel::Rules;
    }

    fn press(&mut self, b: &Board, button: Button) {
        self.sfx(Sfx::Click, 0.8);
        if self.paused_at.is_some() && button != Button::Pause {
            self.toggle_pause();
        }
        if let (Some(_), false) = (&self.viewer, matches!(button, Button::Music | Button::Sound)) {
            return;
        }
        let toggle = |p: Panel, current: Panel| if current == p { Panel::None } else { p };
        match button {
            Button::Game => self.panel = toggle(Panel::Game, self.panel),
            Button::Undo => self.undo(b),
            Button::Redo => self.redo_move(b),
            Button::Hint => self.show_hint(),
            Button::Auto => self.auto(b),
            Button::Pause => self.toggle_pause(),
            Button::Stats => {
                self.panel = toggle(Panel::Stats, self.panel);
                self.confirm_reset = false;
            }
            Button::Settings => self.panel = toggle(Panel::Settings, self.panel),
            Button::Help if self.panel == Panel::Rules => self.panel = Panel::None,
            Button::Help => self.open_guide(),
            Button::Sound => {
                self.settings.sound = !self.settings.sound;
                self.save_settings();
                self.say(if self.settings.sound { "Sound effects on." } else { "Sound effects off." });
            }
            Button::Music => {
                self.settings.music = !self.settings.music;
                self.save_settings();
                self.say(if self.settings.music { "Music on." } else { "Music off." });
            }
        }
    }

    // ----- Finding things under the mouse ----------------------------------

    fn buttons(&self, b: &Board) -> Vec<(Button, Area, String)> {
        let mut buttons = if tall() {
            self.phone_buttons(b)
        } else if wide() {
            self.rail_buttons(b)
        } else {
            self.header_buttons(b)
        };
        if self.viewer.is_some() {
            // Only the sound: the rest is about the game being played.
            buttons.retain(|(button, _, _)| matches!(button, Button::Music | Button::Sound));
        }
        buttons
    }

    fn header_buttons(&self, b: &Board) -> Vec<(Button, Area, String)> {
        let size = BUTTON_LABEL_SIZE * b.ui;
        let mut x = 10.0 * b.ui;
        let mut out = Vec::new();
        for (i, button) in BUTTONS.iter().enumerate() {
            let label = match button {
                Button::Pause if self.paused_at.is_some() => "Resume".to_string(),
                _ if i < HEADER_LABELS.len() => HEADER_LABELS[i].to_string(),
                _ => String::new(),
            };
            let w = if label.is_empty() {
                36.0 * b.ui
            } else {
                b.text_size(&label, size).width.max(b.text_size(HEADER_LABELS[i.min(6)], size).width) + 22.0 * b.ui
            };
            out.push((*button, Area { x, y: 8.0 * b.ui, w, h: 32.0 * b.ui }, label));
            x += w + 6.0 * b.ui;
        }
        out
    }

    /// On a phone: four small buttons at the top, and those used all the time at the bottom,
    /// within reach of a thumb.
    fn phone_buttons(&self, b: &Board) -> Vec<(Button, Area, String)> {
        let (sw, sh, u) = (screen_width(), screen_height(), b.ui);
        let top = [Button::Pause, Button::Stats, Button::Settings, Button::Help];
        let mut out: Vec<_> = (0..4)
            .map(|i| {
                let x = sw - (6.0 + 44.0 * (4 - i) as f32) * u;
                (top[i], Area { x, y: 4.0 * u, w: 40.0 * u, h: b.header_h - 8.0 * u }, String::new())
            })
            .collect();
        if self.shows_toolbar() {
            let (n, gap) = (5, 6.0 * u);
            let w = (sw - gap * (n + 1) as f32) / n as f32;
            out.extend((0..n).map(|i| {
                let area = Area { x: gap + i as f32 * (w + gap), y: sh - b.toolbar_h + 7.0 * u, w, h: 48.0 * u };
                (BUTTONS[i], area, HEADER_LABELS[i].to_string())
            }));
        }
        out
    }

    /// On a wide screen: the same buttons down the right side. Panels need the whole screen.
    fn rail_buttons(&self, b: &Board) -> Vec<(Button, Area, String)> {
        if self.panel != Panel::None {
            return Vec::new();
        }
        let (sh, u) = (screen_height(), b.ui);
        let gap = 6.0 * u;
        let (x, w) = (b.right + gap, screen_width() - b.right - 2.0 * gap);
        let small = [Button::Pause, Button::Stats, Button::Settings, Button::Help];
        let half = (w - gap) / 2.0;
        let mut out: Vec<_> = (0..4)
            .map(|i| {
                let (across, down) = ((i % 2) as f32, (i / 2) as f32);
                let area =
                    Area { x: x + across * (half + gap), y: gap + down * (36.0 * u + gap), w: half, h: 36.0 * u };
                (small[i], area, String::new())
            })
            .collect();
        if self.paused_at.is_none() {
            // Up from the bottom, where the thumb is.
            let h = ((sh - 72.0 * u - 8.0 * gap) / 5.0).min(56.0 * u);
            out.extend((0..5).map(|i| {
                let area = Area { x, y: sh - (5 - i) as f32 * (h + gap), w, h };
                (BUTTONS[i], area, HEADER_LABELS[i].to_string())
            }));
        }
        out
    }

    /// A panel, the How to play page and the pause screen take the place of the buttons at
    /// the bottom.
    fn shows_toolbar(&self) -> bool {
        tall() && self.panel == Panel::None && self.paused_at.is_none()
    }

    /// The buttons on the panel after a win, with their keys where there is a keyboard.
    fn win_buttons(&self, b: &Board) -> Vec<(Action, Area, String)> {
        let items = if self.lesson {
            [
                (Action::Level(Level::Par(1)), "Play a calm deal", ""),
                (Action::NewGame, "New game", "N"),
                (Action::Rules, "How to play", "F1"),
                (Action::Restart, "Once more", "R"),
            ]
        } else {
            [
                (Action::NewGame, "New game", "N"),
                (Action::Restart, "Play it again", "R"),
                (Action::Review, "Review", "V"),
                (Action::CopyResult, "Copy result", "C"),
            ]
        };
        let (u, panel) = (b.ui, win_panel_area(b));
        let gap = 10.0 * u;
        let (w, h) = ((panel.w - 3.0 * gap) / 2.0, 46.0 * u);
        let place = |i: usize| Area {
            x: panel.x + gap + (i % 2) as f32 * (w + gap),
            y: panel.y + panel.h - (2 - i / 2) as f32 * (h + gap),
            w,
            h,
        };
        let label = |text: &str, key: &str| {
            if touch() || key.is_empty() {
                text.to_string()
            } else {
                format!("{text} ({key})")
            }
        };
        items.into_iter().enumerate().map(|(i, (action, text, key))| (action, place(i), label(text, key))).collect()
    }

    /// The card under the mouse, if it can be picked up: its pile, its place there, and
    /// its top-left corner.
    fn hit(&self, b: &Board, m: Vec2) -> Option<(usize, usize, Vec2)> {
        self.game.piles().iter().enumerate().find_map(|(pile, cards)| {
            let i = cards.len().checked_sub(1)?;
            let pos = b.card_positions(cards, pile)[i];
            let mut area = b.card_at(pos);
            if touch() {
                // A little room around the card for a finger that lands beside it.
                let (side, below) = (3.0 * b.ui, 16.0 * b.ui);
                area = Area { x: area.x - side, w: area.w + 2.0 * side, h: area.h + below, ..area };
            }
            (area.contains(m) && self.game.can_pick(pile, i)).then_some((pile, i, pos))
        })
    }

    /// The column under the mouse, counting its flip button.
    fn column_at(&self, b: &Board, m: Vec2) -> Option<usize> {
        self.columns(b).find(|&p| b.pile_area(&self.game, p).contains(m) || b.flip_area(p).contains(m))
    }

    /// The pile numbers of the columns.
    fn columns(&self, b: &Board) -> impl Iterator<Item = usize> {
        let kinds: Vec<PileKind> = b.layout.spots.iter().map(|s| s.kind).collect();
        (0..kinds.len()).filter(move |&p| kinds[p] == PileKind::Tableau)
    }

    /// Where dragged cards would land: the pile they overlap most where the move is
    /// allowed, or else simply the one they overlap most (to explain why not).
    fn drop_target(&self, b: &Board, drag: &Drag, m: Vec2) -> Option<usize> {
        let top_left = drag.held_at(m);
        let held = b.card_at(top_left);
        let mut options: Vec<(f32, usize)> = (0..b.layout.spots.len())
            .filter(|&p| p != drag.pile)
            .map(|p| (held.overlap(&b.pile_area(&self.game, p)), p))
            .filter(|(o, _)| *o > 0.0)
            .collect();
        options.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let legal =
            |to: usize| self.game.clone().apply(GMove::Cards { from: drag.pile, start: drag.start, to }).is_ok();
        options.iter().find(|(_, p)| legal(*p)).or(options.first()).map(|(_, p)| *p)
    }

    /// The areas a move starts from and goes to, for showing hints.
    fn move_areas(&self, b: &Board, mv: GMove) -> (Area, Option<Area>) {
        let piles = self.game.piles();
        match mv {
            GMove::Flip { pile } => (b.pile_area(&self.game, pile), Some(b.flip_area(pile))),
            GMove::Cards { from, start, to } => {
                let pos = b.card_positions(piles[from], from);
                let from_area = pos[start.min(pos.len().saturating_sub(1))..]
                    .iter()
                    .fold(b.card_at(pos[start.min(pos.len().saturating_sub(1))]), |a, p| a.union(&b.card_at(*p)));
                let to_pos = b.card_positions(piles[to], to);
                let to_area = to_pos.last().map(|p| b.card_at(*p)).unwrap_or_else(|| b.spot_area(to));
                (from_area, Some(to_area))
            }
        }
    }

    // ----- Keyboard play ------------------------------------------------------

    /// Every place the keyboard focus can go: the front card of each pile, or its empty
    /// place.
    fn focus_points(&self, b: &Board) -> Vec<(usize, usize, Vec2)> {
        let point = |(pile, cards): (usize, &&[Card])| {
            let pos = b.card_positions(cards, pile).last().copied().unwrap_or_else(|| b.spot(pile));
            (pile, cards.len().saturating_sub(1), pos)
        };
        self.game.piles().iter().enumerate().map(point).collect()
    }

    fn move_focus(&mut self, b: &Board, dx: f32, dy: f32) {
        let points = self.focus_points(b);
        if points.is_empty() {
            return;
        }
        let current = self.focus.and_then(|(p, i)| points.iter().find(|(pp, ii, _)| *pp == p && *ii == i)).map(|x| x.2);
        let Some(here) = current else {
            self.focus =
                points.iter().find(|(p, i, _)| self.game.can_pick(*p, *i)).or(points.first()).map(|(p, i, _)| (*p, *i));
            return;
        };
        // The nearest point in the chosen direction (sideways distance counts extra).
        let best = points
            .iter()
            .filter_map(|(p, i, pos)| {
                let d = *pos - here;
                let ahead = d.x * dx + d.y * dy;
                let side = (d.x * dy - d.y * dx).abs();
                (ahead > 2.0).then_some((ahead + side * 2.5, *p, *i))
            })
            .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        if let Some((_, p, i)) = best {
            self.focus = Some((p, i));
        }
    }

    /// Enter or Space: pick up the cards in focus, or put picked-up cards down here.
    fn keyboard_activate(&mut self, b: &Board) {
        let Some((pile, idx)) = self.focus else {
            self.move_focus(b, 1.0, 0.0);
            return;
        };
        match self.selected {
            None => {
                if self.game.can_pick(pile, idx) {
                    self.selected = Some((pile, idx));
                    self.sfx(Sfx::Pick, 0.7);
                } else {
                    self.sfx(Sfx::Bonk, 0.8);
                    self.say("That card can't be picked up.");
                }
            }
            Some((from, start)) if from == pile => {
                // The same pile again: let go, or send it to the best place.
                self.selected = None;
                if start == idx {
                    self.quick_move(b, from, start);
                }
            }
            Some((from, start)) => {
                if self.perform(b, Order::Normal, 0.0, |g| g.apply(GMove::Cards { from, start, to: pile }), None) {
                    self.selected = None;
                    let len = self.game.piles()[pile].len();
                    self.focus = Some((pile, len.saturating_sub(1)));
                }
            }
        }
    }

    // ----- Input, once per frame --------------------------------------------

    fn update(&mut self, b: &Board, sounds: &mut Sounds) {
        let now = get_time();
        let m = pointer();
        if touch() && get_frame_time() > AWAY {
            self.back_from_away(get_frame_time() as f64);
        }
        self.anims.retain(|a| !a.done(now));
        self.keep_up_to_date();

        if self.viewer.is_some() {
            self.last_input = now;
            self.stop_the_clock();
            self.move_boats();
            self.update_viewer(b, m);
            self.run_effects(b, sounds);
            self.particles.update();
            return;
        }

        self.check_review();
        self.check_planner();
        self.keep_checking();
        self.check_for_losing_move();
        self.undo_alert_sparks(b);
        self.move_boats();

        // A deal found in the background?
        if let Some(p) = &self.pending {
            if let Ok((seed, par)) = p.rx.try_recv() {
                let (deck, daily, chosen) = (p.deck, p.daily, p.chosen);
                self.deal(b, deck, seed, par, daily);
                if let Some(date) = daily {
                    let which = if self.late { "The challenge of" } else { "Today's challenge:" };
                    self.say(format!("{which} {}. Good luck!", settings::short_date(date)));
                } else if chosen && par.is_none() {
                    self.say("A rare one: this deal can't be won with four flips.");
                }
            }
        }

        // Any input at all counts as activity (for the automatic pause).
        let any_key = get_last_key_pressed().is_some();
        let mouse_moved = (m - self.last_mouse).length() > 1.0;
        self.last_mouse = m;
        if any_key || mouse_moved || is_mouse_button_pressed(MouseButton::Left) {
            self.last_input = now;
        }
        self.touched |= any_key || is_mouse_button_pressed(MouseButton::Left);
        if self.paused_at.is_none()
            && self.started_at.is_some()
            && self.won_at.is_none()
            && now - self.last_input > IDLE_PAUSE
        {
            self.toggle_pause();
            self.say(if touch() {
                "Paused because you stepped away."
            } else {
                "Paused because you stepped away. Click or press P to continue."
            });
        }

        // Winning: record it, and start the celebration once the cards have settled.
        if self.game.is_won() {
            if self.won_at.is_none() {
                self.won_at = Some(now);
                self.record_win();
            }
            if matches!(self.cascade, CascadeState::NotStarted) && self.anims.is_empty() {
                if self.settings.celebration && self.settings.animations != Animations::Minimal {
                    self.cascade = CascadeState::Running(Box::new(Cascade::new(self.cascade_cards(b), self.seed)));
                    self.effects.push((now, Effect::Confetti));
                } else {
                    self.cascade = CascadeState::Done;
                }
                self.sfx(Sfx::Win, 1.0);
            }
        } else {
            self.won_at = None; // undo can "un-win"
            self.cascade = CascadeState::NotStarted;
        }
        let (cascade_done, bounces) = match &mut self.cascade {
            CascadeState::Running(c) => {
                let bounces = c.update(b);
                (c.finished(), bounces)
            }
            _ => (false, 0),
        };
        if bounces > 0 {
            self.sfx(Sfx::Bounce, 0.35);
        }
        if cascade_done {
            self.cascade = CascadeState::Done;
        }

        // Reading the rules: the page scrolls, and the clock waits.
        if self.panel == Panel::Rules {
            self.last_input = now;
            self.stop_the_clock();
            if self.guide.update(b, m) {
                self.sfx(Sfx::Click, 0.8);
                self.panel = Panel::None;
                return;
            }
        }

        self.keyboard_input(b);
        self.mouse_input(b, m);

        // A few sparks drift up around a hint while it shows.
        if let Some((mv, at)) = self.hint {
            if now - at < HINT_TIME && self.settings.animations != Animations::Minimal {
                let (from, _) = self.move_areas(b, mv);
                if self.particles.range(0.0, 1.0) < 0.6 {
                    self.particles.shimmer(from, b.ui);
                }
            }
        }

        self.run_effects(b, sounds);
        self.particles.update();
    }

    /// Look for a newer version now and then, and tell the player about it.
    fn keep_up_to_date(&mut self) {
        if self.settings.updates && self.updates.due() {
            self.updates.look();
        }
        match self.updates.catch_up() {
            Some(updates::Outcome::Found) => self.announce_update(),
            Some(updates::Outcome::Ready) => {
                self.save_current();
                // Someone who went back to playing isn't interrupted.
                if self.panel == Panel::Updates && updates::restart() {
                    macroquad::miniquad::window::order_quit();
                } else {
                    self.say("The update is ready. You'll have it the next time you open the game.");
                }
            }
            None => {}
        }
    }

    /// Offer a new version, once. After that, a dot on the Settings button is the reminder.
    fn announce_update(&mut self) {
        let Some(release) = &self.updates.release else { return };
        let version = release.version.clone();
        if self.settings.update_seen == version || self.panel == Panel::Updates {
            return;
        }
        if !self.touched && self.panel == Panel::None {
            self.panel = Panel::Updates;
        } else {
            // In the middle of something, a panel would be in the way.
            self.say(format!("Version {version} is out. You can update in Settings."));
        }
        self.settings.update_seen = version;
        self.save_settings();
    }

    /// Leave this frame out of the time played.
    fn stop_the_clock(&mut self) {
        if self.started_at.is_some() && self.won_at.is_none() && self.paused_at.is_none() {
            self.paused_total += get_frame_time() as f64;
        }
    }

    /// Another app was in front for a while: the clock doesn't count that time.
    fn back_from_away(&mut self, secs: f64) {
        if self.started_at.is_some() && self.won_at.is_none() && self.paused_at.is_none() {
            self.paused_total += secs;
        }
        self.last_input = get_time();
        self.drag = None;
    }

    /// The phone was turned, or the window resized: everything has a new place, so cards on
    /// their way go straight there, and a held card goes back.
    fn screen_changed(&mut self) {
        self.anims.clear();
        self.home_effects.clear();
        self.drag = None;
        self.slider = None;
    }

    /// Whether the phone's Back button has something to close. If not, it leaves the game.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    fn can_go_back(&self) -> bool {
        self.panel != Panel::None || self.paused_at.is_some() || self.viewer.is_some()
    }

    fn keyboard_input(&mut self, b: &Board) {
        if self.drag.is_some() || self.pending.is_some() {
            return;
        }
        let ctrl = is_key_down(KeyCode::LeftControl)
            || is_key_down(KeyCode::RightControl)
            || is_key_down(KeyCode::LeftSuper)
            || is_key_down(KeyCode::RightSuper);
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        if is_key_pressed(KeyCode::F1) {
            if self.paused_at.is_some() {
                self.toggle_pause();
            }
            if self.panel == Panel::Rules {
                self.panel = Panel::None;
            } else {
                self.open_guide();
            }
            return;
        }
        if is_key_pressed(KeyCode::Back) && self.paused_at.is_some() {
            self.toggle_pause();
            return;
        }
        if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Back) {
            if self.panel != Panel::None {
                self.panel = Panel::None;
            } else {
                self.selected = None;
            }
            return;
        }
        if self.panel != Panel::None {
            self.panel_keys(b, ctrl); // a panel is open: only its own keys work
            return;
        }
        if self.paused_at.is_some() {
            if is_key_pressed(KeyCode::P) || is_key_pressed(KeyCode::Space) || is_key_pressed(KeyCode::Enter) {
                self.toggle_pause();
            }
            return;
        }
        let arrows = [
            (KeyCode::Left, -1.0, 0.0),
            (KeyCode::Right, 1.0, 0.0),
            (KeyCode::Up, 0.0, -1.0),
            (KeyCode::Down, 0.0, 1.0),
        ];
        for (key, dx, dy) in arrows {
            if is_key_pressed(key) {
                self.keyboard = true;
                self.move_focus(b, dx, dy);
                return;
            }
        }
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
            self.keyboard = true;
            self.keyboard_activate(b);
        } else if (ctrl && shift && is_key_pressed(KeyCode::Z))
            || (ctrl && is_key_pressed(KeyCode::Y))
            || (!ctrl && is_key_pressed(KeyCode::Y))
        {
            self.redo_move(b);
        } else if is_key_pressed(KeyCode::U) || (ctrl && is_key_pressed(KeyCode::Z)) {
            self.undo(b);
        } else if is_key_pressed(KeyCode::N) {
            self.ask_to_start(b, Next::Deal);
        } else if is_key_pressed(KeyCode::R) {
            self.restart(b);
        } else if is_key_pressed(KeyCode::V) {
            self.open_review();
        } else if is_key_pressed(KeyCode::C) && self.game.is_won() && !self.lesson {
            self.copy_result();
        } else if is_key_pressed(KeyCode::P) {
            self.toggle_pause();
        } else if is_key_pressed(KeyCode::H) {
            self.show_hint();
        } else if is_key_pressed(KeyCode::M) {
            self.press(b, Button::Music);
        } else if is_key_pressed(KeyCode::S) {
            self.press(b, Button::Sound);
        } else if is_key_pressed(KeyCode::A) {
            self.auto(b);
        } else if is_key_pressed(KeyCode::F) {
            // The column in focus, or the one under the mouse.
            let pile = if self.keyboard { self.focus.map(|f| f.0) } else { self.column_at(b, self.last_mouse) };
            match pile.filter(|&p| b.layout.spots[p].kind == PileKind::Tableau) {
                Some(p) => self.flip(b, p),
                None => self.say("Point at a column and press F to turn it over."),
            }
        }
    }

    fn mouse_input(&mut self, b: &Board, m: Vec2) {
        // (A second finger while a card is held changes nothing.)
        if is_mouse_button_pressed(MouseButton::Left) && self.drag.is_none() {
            self.keyboard = false;
            let button = self.buttons(b).into_iter().find(|(_, area, _)| area.contains(m));
            if let Some((button, _, _)) = button {
                self.press(b, button);
                return;
            }
            if self.pending.is_some() {
                return;
            }
            if self.panel == Panel::Rules {
                return; // the page handles its own clicks
            }
            if self.panel != Panel::None {
                self.panel_press(b, m);
                return;
            }
            if self.paused_at.is_some() {
                self.toggle_pause();
                return;
            }
            if matches!(self.cascade, CascadeState::Running(_)) {
                self.cascade = CascadeState::Done; // click to skip the celebration
                return;
            }
            if self.won_at.is_some() {
                if matches!(self.cascade, CascadeState::Done) {
                    let pressed = self.win_buttons(b).into_iter().find(|(_, area, _)| area.contains(m));
                    if let Some((action, _, _)) = pressed {
                        self.sfx(Sfx::Click, 0.8);
                        self.act(b, action);
                    }
                    return;
                }
                self.anims.clear(); // click to skip the last cards going home
                self.home_effects.clear();
                return;
            }
            self.selected = None;
            if let Some(pile) = self.columns(b).find(|&p| b.flip_area(p).contains(m)) {
                self.flip(b, pile);
                return;
            }
            if let Some((pile, start, pos)) = self.hit(b, m) {
                let cards = self.game.piles()[pile][start..].to_vec();
                let keys: HashSet<Key> = cards.iter().map(|c| c.key()).collect();
                self.anims.retain(|a| !keys.contains(&a.card.key()));
                self.drag = Some(Drag { pile, start, cards, grab: m - pos, begin: m, moved: false, lift: 0.0 });
                self.sfx(Sfx::Pick, 0.7);
            }
        }

        if is_mouse_button_pressed(MouseButton::Right)
            && self.panel == Panel::None
            && self.paused_at.is_none()
            && self.won_at.is_none()
            && self.drag.is_none()
        {
            if let Some(pile) = self.column_at(b, m) {
                self.flip(b, pile);
            }
        }

        if self.slider.is_some() {
            if is_mouse_button_down(MouseButton::Left) {
                self.panel_drag(b, m);
            } else {
                self.slider = None;
                self.save_settings();
            }
        }

        if let Some(drag) = &mut self.drag {
            if (m - drag.begin).length() > if touch() { 9.0 } else { 5.0 } * b.ui {
                drag.moved = true;
            }
            if touch() && drag.moved {
                drag.lift += (0.55 * b.ch - drag.lift) * (get_frame_time() * 14.0).min(1.0);
            }
        }

        if is_mouse_button_released(MouseButton::Left) {
            if let Some(drag) = self.drag.take() {
                if !drag.moved {
                    self.quick_move(b, drag.pile, drag.start);
                } else {
                    let held = Some((&drag.cards[..], drag.held_at(m)));
                    match self.drop_target(b, &drag, m) {
                        Some(to) => {
                            let (from, start) = (drag.pile, drag.start);
                            self.perform(b, Order::Normal, 0.0, |g| g.apply(GMove::Cards { from, start, to }), held);
                        }
                        // Dropped somewhere that isn't a pile: slide back.
                        None => {
                            self.perform(b, Order::Normal, 0.0, |_| Err(String::new()), held);
                            self.message.clear();
                        }
                    }
                }
            }
        }
    }

    /// The cards that jump off the foundations in the win cascade, top cards first, taking
    /// turns between piles.
    fn cascade_cards(&self, b: &Board) -> Vec<(Card, Vec2)> {
        let piles = self.game.piles();
        let kinds: Vec<PileKind> = b.layout.spots.iter().map(|s| s.kind).collect();
        let mut stacks: Vec<(Vec<Card>, Vec2)> = (0..piles.len())
            .filter(|&p| kinds[p] == PileKind::Foundation)
            .map(|p| (piles[p].to_vec(), b.spot(p)))
            .collect();
        let mut out = Vec::new();
        while stacks.iter().any(|(s, _)| !s.is_empty()) {
            for (s, pos) in stacks.iter_mut() {
                if let Some(c) = s.pop() {
                    out.push((c, *pos));
                }
            }
        }
        out
    }

    /// Play the sounds and start the particle bursts whose time has come.
    fn run_effects(&mut self, b: &Board, sounds: &mut Sounds) {
        let now = get_time();
        let (due, later): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.effects).into_iter().partition(|(at, _)| *at <= now);
        self.effects = later;
        let (home, later): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.home_effects).into_iter().partition(|(at, _, _)| *at <= now);
        self.home_effects = later;
        let due = due.into_iter().chain(home.into_iter().map(|(at, effect, _)| (at, effect)));
        let quiet = self.settings.animations == Animations::Minimal;
        for (_, effect) in due {
            match effect {
                Effect::Sound(sfx, volume) => {
                    if self.settings.sound {
                        sounds.play(sfx, volume * self.settings.sound_volume);
                    }
                }
                Effect::TestSound => sounds.play_test(),
                Effect::Sparkle(area) if !quiet => self.particles.sparkle(area, b.ui),
                Effect::Dust(area) if !quiet => self.particles.dust(area, b.ui),
                Effect::Splash(at) if !quiet => self.particles.splash(at, b.ui),
                Effect::Confetti if !quiet => self.particles.confetti(b.ui),
                _ => {}
            }
        }
    }

    // ----- Drawing, once per frame -------------------------------------------

    fn draw(&self, b: &Board) {
        let theme = b.style.theme;
        clear_background(theme.table);
        let now = get_time();
        let m = pointer();

        if self.pending.is_some() {
            self.draw_header(b, m);
            let c = vec2(b.right / 2.0, screen_height() / 2.0);
            let line = Area { x: 0.0, y: c.y - 20.0 * b.ui, w: b.right, h: 40.0 * b.ui };
            b.text_fit("Shuffling for the right deal...", &line, 24.0 * b.ui, TEXT_LIGHT);
            let dots = ((now * 3.0) as usize) % 4;
            b.text_centered(&".".repeat(dots), c.x, c.y + 30.0 * b.ui, 24.0 * b.ui, TEXT_SOFT);
            return;
        }
        if self.paused_at.is_some() {
            self.draw_header(b, m);
            self.draw_paused(b);
            return;
        }

        if self.panel == Panel::Rules {
            let still = self.settings.animations == Animations::Minimal;
            self.guide.draw(b, m, if still { 0.0 } else { now as f32 });
            self.draw_header(b, m);
            return;
        }

        // Cards drawn elsewhere this frame: moving, held by the mouse, or flying off.
        let mut skip: HashSet<Key> = self.anims.iter().filter(|a| !a.done(now)).map(|a| a.card.key()).collect();
        if let Some(drag) = &self.drag {
            skip.extend(drag.cards.iter().map(|c| c.key()));
        }
        match &self.cascade {
            CascadeState::Running(c) => skip.extend(c.launched.iter().copied()),
            CascadeState::Done if self.game.is_won() => {
                let piles = self.game.piles();
                for (p, s) in b.layout.spots.iter().enumerate() {
                    if s.kind == PileKind::Foundation {
                        skip.extend(piles[p].iter().map(|c| c.key()));
                    }
                }
            }
            _ => {}
        }

        self.draw_header(b, m);
        draw_harbour(
            b,
            &b.harbour_area(),
            &self.boats,
            if self.settings.animations == Animations::Minimal { 0.0 } else { now as f32 },
        );
        self.draw_scoreboard(b);
        self.draw_flip_buttons(b, m);
        // Moving cards, cards waiting for their turn to go home, and cards that lie on those.
        let placed = b.placements(&self.game);
        let mut moving = stacking(&placed, &self.anims, now);
        moving.retain(|(k, anim)| anim.is_some() || !skip.contains(k));
        skip.extend(moving.iter().map(|(k, _)| *k));
        self.draw_piles(b, &skip);
        self.draw_highlights(b, m, now);

        for (k, anim) in moving {
            let Some(a) = anim else {
                let p = &placed[&k];
                draw_card(b, &card_of(&self.game, k), p.pos.x, p.pos.y);
                continue;
            };
            let (pos, face_up, squeeze) = a.current(now);
            let card = Card { face_up, ..a.card };
            match a.tipping(now) {
                Some((middle, scale)) => {
                    // Squash the whole card, pictures and all, towards the column's middle.
                    let centre = vec3(pos.x + b.cw / 2.0, middle, 0.0);
                    let tip = Mat4::from_translation(centre)
                        * Mat4::from_scale(scale.extend(1.0))
                        * Mat4::from_translation(-centre);
                    // SAFETY: only used here, to draw this one card.
                    unsafe { get_internal_gl() }.quad_gl.push_model_matrix(tip);
                    draw_card(b, &card, pos.x, pos.y);
                    unsafe { get_internal_gl() }.quad_gl.pop_model_matrix();
                }
                None => draw_card_squeezed(b, &card, pos.x, pos.y, squeeze),
            }
        }

        // Cards in the player's hand, with a shadow.
        if let Some(drag) = &self.drag {
            let pos = drag.held_at(m);
            let run_h = b.ch + (drag.cards.len() - 1) as f32 * b.step();
            card_shadow(b, pos.x, pos.y, run_h, 1.0);
            for (k, card) in drag.cards.iter().enumerate() {
                draw_card(b, card, pos.x, pos.y + k as f32 * b.step());
            }
        }

        if let CascadeState::Running(c) = &self.cascade {
            c.draw(b);
        }
        self.particles.draw();
        if self.viewer.is_some() {
            self.draw_viewer(b, m);
            return;
        }

        if matches!(self.cascade, CascadeState::Done) && self.game.is_won() && self.panel == Panel::None {
            self.draw_win_panel(b, m);
        }
        if self.panel != Panel::None {
            self.draw_panel(b, m);
        }
        self.draw_note(b, now);
    }

    fn draw_piles(&self, b: &Board, skip: &HashSet<Key>) {
        for (pile, cards) in self.game.piles().iter().enumerate() {
            let spot = b.layout.spots[pile];
            let positions = b.card_positions(cards, pile);
            let mut visible: Vec<usize> = (0..cards.len()).filter(|&i| !skip.contains(&cards[i].key())).collect();
            if visible.is_empty() {
                let area = b.spot_area(pile);
                draw_slot(b, &area);
                if let Some(s) = spot.suit {
                    draw_suit(s, area.x + b.cw / 2.0, area.y + b.ch / 2.0, b.cw * 0.45, b.style.theme.slot_mark);
                }
            }
            if spot.kind == PileKind::Foundation {
                visible = visible.split_off(visible.len().saturating_sub(1)); // only the top one shows
            }
            for i in visible {
                draw_card(b, &cards[i], positions[i].x, positions[i].y);
            }
        }
    }

    /// The button above each column that turns it over.
    fn draw_flip_buttons(&self, b: &Board, m: Vec2) {
        let theme = b.style.theme;
        for pile in self.columns(b) {
            let area = b.flip_area(pile);
            let on = self.game.can_flip(pile);
            let color = if on && area.contains(m) {
                theme.button_hover
            } else if on {
                theme.button
            } else {
                theme.slot
            };
            rounded_rect(area.x, area.y, area.w, area.h, area.h * 0.3, color);
            draw_flip_arrows(&area, if on { TEXT_LIGHT } else { theme.slot_mark });
        }
    }

    fn draw_highlights(&self, b: &Board, m: Vec2, now: f64) {
        // Hint: the cards to move (yellow) and where they go (blue), pulsing. The guided game
        // shows its next move all the time.
        let lesson = if self.lesson && self.anims.is_empty() { self.game.lesson_move() } else { None };
        if let Some((mv, at)) = lesson.map(|mv| (mv, now - now % 0.9)).or(self.hint) {
            if now - at < HINT_TIME {
                let alpha = 0.55 + 0.45 * ((now - at) as f32 * 7.0).sin();
                let (from, to) = self.move_areas(b, mv);
                outline(b, &from, with_alpha(HIGHLIGHT, alpha));
                if let Some(to) = to {
                    outline(b, &to, with_alpha(HINT_TARGET, alpha));
                }
            }
        }
        // Where dragged cards would land, if that's allowed.
        if let Some(drag) = &self.drag {
            if drag.moved {
                if let Some(to) = self.drop_target(b, drag, m) {
                    if self.game.clone().apply(GMove::Cards { from: drag.pile, start: drag.start, to }).is_ok() {
                        let pos = b.card_positions(self.game.piles()[to], to);
                        let area = pos.last().map(|p| b.card_at(*p)).unwrap_or_else(|| b.spot_area(to));
                        outline(b, &area, HIGHLIGHT);
                    }
                }
            }
        }
        // Keyboard: cards picked up (yellow) and the focus (blue).
        let piles = self.game.piles();
        if let Some((p, i)) = self.selected {
            let pos = b.card_positions(piles[p], p);
            if i < pos.len() {
                let area = pos[i..].iter().fold(b.card_at(pos[i]), |a, q| a.union(&b.card_at(*q)));
                outline(b, &area, HIGHLIGHT);
            }
        }
        if self.keyboard {
            if let Some((p, i)) = self.focus {
                let pos = b.card_positions(piles[p], p);
                let area = pos.get(i).map(|q| b.card_at(*q));
                let area = area.unwrap_or_else(|| b.spot_area(p));
                let pulse = 0.65 + 0.35 * ((now * 5.0) as f32).sin();
                outline(b, &area, with_alpha(FOCUS, pulse));
            }
        }
    }

    fn draw_header(&self, b: &Board, m: Vec2) {
        let theme = b.style.theme;
        draw_rectangle(0.0, 0.0, screen_width(), b.header_h, theme.header);
        if wide() && self.panel == Panel::None {
            draw_rectangle(b.right, 0.0, screen_width() - b.right, screen_height(), theme.header);
        }
        if self.shows_toolbar() {
            draw_rectangle(0.0, screen_height() - b.toolbar_h, screen_width(), b.toolbar_h, theme.header);
        }
        let size = BUTTON_LABEL_SIZE * b.ui;
        let buttons = self.buttons(b);
        for (button, area, label) in &buttons {
            let active = match button {
                Button::Game => self.panel == Panel::Game,
                Button::Stats => self.panel == Panel::Stats,
                Button::Settings => self.panel == Panel::Settings,
                Button::Help => self.panel == Panel::Rules,
                Button::Pause => self.paused_at.is_some(),
                _ => false,
            };
            let disabled = match button {
                Button::Undo => self.history.is_empty(),
                Button::Redo => self.redo.is_empty(),
                _ => false,
            };
            let mut color = if active {
                theme.button_on
            } else if area.contains(m) && !disabled {
                theme.button_hover
            } else {
                theme.button
            };
            let alert =
                if *button == Button::Undo { self.undo_alert.map(|start| (get_time() - start) as f32) } else { None };
            if let Some(t) = alert {
                // Flashing towards a warm colour, fading out over the last second.
                let fade = (UNDO_ALERT_TIME as f32 - t).clamp(0.0, 1.0);
                let pulse = (0.5 + 0.5 * (t * 2.0 * std::f32::consts::PI * 1.4).sin()) * fade;
                let warm = Color::new(0.85, 0.36, 0.20, 1.0);
                color = Color::new(
                    color.r + (warm.r - color.r) * pulse,
                    color.g + (warm.g - color.g) * pulse,
                    color.b + (warm.b - color.b) * pulse,
                    1.0,
                );
            }
            rounded_rect(area.x, area.y, area.w, area.h, 6.0 * b.ui, color);
            if let Some(t) = alert {
                // A ring of colour travelling round the border.
                let fade = (UNDO_ALERT_TIME as f32 - t).clamp(0.0, 1.0);
                let ring = Area {
                    x: area.x - 2.0 * b.ui,
                    y: area.y - 2.0 * b.ui,
                    w: area.w + 4.0 * b.ui,
                    h: area.h + 4.0 * b.ui,
                };
                let n = 64;
                for i in 0..n {
                    // Each piece overlaps the next a little, so the ring has no gaps.
                    let (s0, s1) = (i as f32 / n as f32, (i as f32 + 1.4) / n as f32);
                    let (p, q) =
                        (around_rounded_rect(&ring, 8.0 * b.ui, s0), around_rounded_rect(&ring, 8.0 * b.ui, s1));
                    draw_line(p.x, p.y, q.x, q.y, 3.0 * b.ui, with_alpha(hue_colour(s0 - t * 0.7), fade));
                }
            }
            let text_colour = if disabled { TEXT_SOFT } else { TEXT_LIGHT };
            match button {
                Button::Sound => draw_speaker(area, self.settings.sound, b.ui),
                Button::Music => draw_music_note(area, self.settings.music, b.ui),
                Button::Settings => draw_gear(area, b.ui, color),
                Button::Stats if touch() => draw_bars(area, b.ui),
                Button::Pause if touch() => draw_pause(area, self.paused_at.is_some(), b.ui),
                Button::Help => {
                    b.text_centered("?", area.x + area.w / 2.0, area.y + area.h / 2.0, size * 1.15, TEXT_LIGHT)
                }
                _ => b.text_centered(label, area.x + area.w / 2.0, area.y + area.h / 2.0, size, text_colour),
            }
            if *button == Button::Settings && self.updates.release.is_some() {
                // A newer version is waiting there.
                draw_circle(area.x + area.w - 5.0 * b.ui, area.y + 5.0 * b.ui, 5.0 * b.ui, HIGHLIGHT);
            }
        }
        if tall() {
            self.draw_phone_title(b);
            return;
        }
        if wide() {
            if self.panel != Panel::Rules && self.pending.is_none() && self.paused_at.is_none() {
                self.draw_wide_title(b);
            }
            return;
        }
        // On the right: which deal this is.
        let end = buttons.last().map(|(_, a, _)| a.x + a.w).unwrap_or(0.0);
        let room = screen_width() - end - 24.0 * b.ui;
        let name = match self.daily {
            _ if self.lesson => "Guided game".to_string(),
            Some(d) => format!("Daily challenge, {}", settings::short_date(d)),
            None => format!("{} #{}", self.game.deck().name(), self.seed),
        };
        let choices = if self.game.practice() {
            [format!("Practice, {name}"), "Practice".to_string()]
        } else {
            let short = if self.lesson { name.clone() } else { format!("#{}", self.seed) };
            [name, short]
        };
        // Before the name, whether the game can be won: a coloured dot and a word. While
        // a new position is being checked, the last answer stays, dimmed.
        let small = size * 0.9;
        let outlook = self.outlook_shown();
        let outlook_w = outlook.map_or(0.0, |(label, _, _)| b.text_size(label, small).width + 14.0 * b.ui);
        let gap = 18.0 * b.ui;
        let mut fits = choices.iter().find(|t| b.text_size(t, size).width + outlook_w + gap <= room);
        let mut with_outlook = outlook.is_some();
        if fits.is_none() {
            fits = choices.iter().find(|t| b.text_size(t, size).width <= room);
            with_outlook = false;
        }
        if let Some(text) = fits {
            let w = b.text_size(text, size).width;
            let right = screen_width() - 14.0 * b.ui;
            b.text_centered(text, right - w / 2.0, b.header_h / 2.0, size, TEXT_SOFT);
            if let (true, Some((label, colour, alpha))) = (with_outlook, outlook) {
                let x = right - w - gap - outlook_w;
                let y = b.header_h / 2.0;
                draw_circle(x + 4.0 * b.ui, y, 4.0 * b.ui, with_alpha(colour, alpha));
                let lw = b.text_size(label, small).width;
                b.text_centered(label, x + 14.0 * b.ui + lw / 2.0, y, small, with_alpha(colour, alpha * 0.9));
            }
        }
    }

    /// Whether the game can be won, as the header shows it: a word, its colour and how
    /// strong that is.
    fn outlook_shown(&self) -> Option<(&'static str, Color, f32)> {
        if !self.shows_outlook() {
            return None;
        }
        Some(match self.outlook() {
            Some(o) => {
                self.last_outlook.set(Some(o));
                (o.label(), o.colour(), 1.0)
            }
            None => match self.last_outlook.get() {
                Some(o) => (o.label(), o.colour(), 0.45),
                None => ("Checking", TEXT_SOFT, 0.6),
            },
        })
    }

    /// At the top left of a phone's screen: which deal this is, and below it whether it can
    /// still be won.
    fn draw_phone_title(&self, b: &Board) {
        let u = b.ui;
        let name = match self.daily {
            _ if self.lesson => "Guided game".to_string(),
            Some(d) => format!("Daily, {}", settings::short_date(d)),
            None => format!("{} #{}", self.game.deck().name(), self.seed),
        };
        let name = if self.game.practice() { format!("Practice, {name}") } else { name };
        let room = screen_width() - 200.0 * u;
        let natural = b.text_size(&name, 14.0 * u).width;
        let size = 14.0 * u * (room / natural).min(1.0);
        let outlook = self.outlook_shown();
        let y = if outlook.is_some() { 20.0 * u } else { 28.0 * u };
        b.text(&name, 12.0 * u, y, size, TEXT_LIGHT);
        if let Some((label, colour, alpha)) = outlook {
            draw_circle(16.0 * u, 32.5 * u, 4.0 * u, with_alpha(colour, alpha));
            b.text(label, 25.0 * u, 37.0 * u, 13.0 * u, with_alpha(colour, alpha));
        }
    }

    /// The same on a wide screen, above the boats: there is little room across, so the deal's
    /// name takes two lines.
    fn draw_wide_title(&self, b: &Board) {
        let (area, u) = (b.title_area(), b.ui);
        let number = format!("#{}", self.seed);
        let (first, second) = match self.daily {
            _ if self.lesson => ("Guided game", String::new()),
            Some(d) => ("Daily challenge", settings::short_date(d)),
            None if self.game.practice() => ("Practice", number),
            None => (self.game.deck().name(), number),
        };
        let fit = |text: &str, size: f32, room: f32| size * (room / b.text_size(text, size).width.max(1.0)).min(1.0);
        b.text(first, area.x, area.y + 12.0 * u, fit(first, 14.0 * u, area.w), TEXT_LIGHT);
        b.text(&second, area.x, area.y + 28.0 * u, fit(&second, 14.0 * u, area.w), TEXT_LIGHT);
        if let Some((label, colour, alpha)) = self.outlook_shown() {
            let y = area.y + if second.is_empty() { 28.0 } else { 44.0 } * u;
            draw_circle(area.x + 4.0 * u, y - 4.5 * u, 4.0 * u, with_alpha(colour, alpha));
            b.text(label, area.x + 13.0 * u, y, fit(label, 13.0 * u, area.w - 13.0 * u), with_alpha(colour, alpha));
        }
    }

    /// Moves, par and time, beside the boats.
    fn draw_scoreboard(&self, b: &Board) {
        let area = b.info_area();
        let par = self.par.map_or("none".to_string(), |par| flips_text(par as u32));
        let mut lines = vec![("Moves", self.game.moves().to_string())];
        if self.game.practice() {
            lines.push(("Flips", self.game.flips_used().to_string()));
        }
        if !self.lesson {
            lines.push(("Par", par));
        }
        lines.push(("Time", format_time(self.elapsed())));
        let texts: Vec<String> = lines.iter().map(|(l, v)| format!("{} {}", l, v)).collect();
        let mut size = if touch() {
            (15.0 * b.ui).min(area.h / (1.55 * texts.len() as f32))
        } else {
            (17.0 * b.ui).min(b.cw * 0.16)
        };
        let widest = texts.iter().map(|t| b.text_size(t, size).width).fold(0.0, f32::max);
        if widest > area.w {
            size *= area.w / widest;
        }
        let line_h = size * 1.55;
        let cx = area.x + area.w / 2.0;
        let mut cy = area.y + area.h / 2.0 - line_h * (texts.len() as f32 - 1.0) / 2.0;
        for ((label, value), text) in lines.iter().zip(&texts) {
            let d = b.text_size(text, size);
            let x = cx - d.width / 2.0;
            let baseline = cy - d.height / 2.0 + d.offset_y;
            let label_w = b.text_size(&format!("{} ", label), size).width;
            b.text(label, x, baseline, size, TEXT_SOFT);
            b.text(value, x + label_w, baseline, size, TEXT_LIGHT);
            cy += line_h;
        }
    }

    /// The message strip at the bottom of the window.
    fn draw_note(&self, b: &Board, now: f64) {
        let text = if !self.message.is_empty() && now - self.message_at < MESSAGE_TIME {
            self.message.as_str()
        } else if self.won_at.is_some() || self.panel != Panel::None {
            return;
        } else if self.selected.is_some() {
            "Move to where the card should go and press Enter (Esc lets go)."
        } else if self.lesson {
            self.lesson_text()
        } else if self.stuck {
            "No moves left. Try Undo, or see where it went wrong: Game, then Review."
        } else if !self.sound_working && now < 12.0 {
            "Sound isn't working on this device. Open Stats for details."
        } else {
            return;
        };
        self.draw_pill(b, text);
    }

    /// What the guided game says about the next move.
    fn lesson_text(&self) -> &'static str {
        match (self.game.moves(), touch()) {
            (0, false) => "Cards go on the next one up or down in the same suit. Click the 7♥, or drag it onto the 6♥.",
            (0, true) => "Cards go on the next one up or down in the same suit. Tap the 7♥, or drag it onto the 6♥.",
            (1, false) => "Any card can go into an empty column. Click the 9♥, which is in the way.",
            (1, true) => "Any card can go into an empty column. Tap the 9♥, which is in the way.",
            (_, false) => "The 4♥ is needed next, but it's at the back. Click the arrows to turn its column over!",
            (_, true) => "The 4♥ is needed next, but it's at the back. Tap the arrows to turn its column over!",
        }
    }

    /// A line of text at the bottom of the window.
    fn draw_pill(&self, b: &Board, text: &str) {
        if touch() {
            // In lines, so that the letters stay large enough to read. On a wide screen it goes
            // below the columns, where there is less height to spare.
            let u = b.ui;
            let (left, size, line_h) = if wide() {
                let side = b.harbour_area();
                (side.x + side.w, 13.0 * u, 16.0 * u)
            } else {
                (0.0, 15.0 * u, 19.0 * u)
            };
            let mut room = b.right - left - 48.0 * u;
            let mut lines = b.wrap(text, size, room);
            while wide() && lines.len() > 1 {
                // Narrower, as long as it takes no more lines: no word is left on its own.
                room -= 10.0 * u;
                let closer = b.wrap(text, size, room);
                if closer.len() > lines.len() {
                    break;
                }
                lines = closer;
            }
            let w = lines.iter().map(|l| b.text_size(l, size).width).fold(0.0, f32::max) + 28.0 * u;
            let h = lines.len() as f32 * line_h + if wide() { 9.0 } else { 11.0 } * u;
            let below = if wide() { 3.0 } else { 6.0 } * u;
            let (x, y) = ((left + b.right - w) / 2.0, screen_height() - b.toolbar_h - h - below);
            rounded_rect(x, y, w, h, 14.0 * u, b.style.theme.panel);
            for (i, line) in lines.iter().enumerate() {
                let middle = y + (h - (lines.len() as f32 - 1.0) * line_h) / 2.0 + line_h * i as f32;
                b.text_centered(line, x + w / 2.0, middle, size, TEXT_LIGHT);
            }
            return;
        }
        let room = screen_width() - 60.0 * b.ui;
        let natural = b.text_size(text, 19.0 * b.ui).width;
        let size = 19.0 * b.ui * (room / natural).min(1.0);
        let w = b.text_size(text, size).width + 36.0 * b.ui;
        let h = 38.0 * b.ui;
        let (x, y) = ((screen_width() - w) / 2.0, screen_height() - h - 10.0 * b.ui);
        rounded_rect(x, y, w, h, h / 2.0, b.style.theme.panel);
        b.text_centered(text, x + w / 2.0, y + h / 2.0, size, TEXT_LIGHT);
    }

    fn draw_paused(&self, b: &Board) {
        let (sw, sh) = (b.right, screen_height());
        let (w, h) = ((420.0 * b.ui).min(sw - 40.0 * b.ui), 170.0 * b.ui);
        let (x, y) = ((sw - w) / 2.0, (sh - h) / 2.0);
        rounded_rect(x, y, w, h, 16.0 * b.ui, b.style.theme.panel);
        b.text_centered("Paused", sw / 2.0, y + 50.0 * b.ui, 40.0 * b.ui, HIGHLIGHT);
        b.text_centered(
            &format!("Time so far: {}", format_time(self.elapsed())),
            sw / 2.0,
            y + 98.0 * b.ui,
            20.0 * b.ui,
            TEXT_LIGHT,
        );
        let how = if touch() { "Tap anywhere to continue" } else { "Click anywhere or press P to continue" };
        b.text_centered(how, sw / 2.0, y + 136.0 * b.ui, 17.0 * b.ui, TEXT_SOFT);
    }

    /// The result as text to send to someone: they can paste it to play the same deal.
    fn copy_result(&mut self) {
        let name = format!("{} #{}", self.game.deck().name(), self.seed);
        let how = if self.game.practice() { "in practice mode with" } else { "with" };
        let par = self.par.map_or(String::new(), |par| format!(" (par is {par})"));
        let text = format!(
            "MoBe Capsize, {name}: I won it {how} {}{par}, in {} moves and {}. Can you beat that?",
            flips_text(self.game.flips_used()),
            self.game.moves(),
            format_time(self.elapsed())
        );
        macroquad::miniquad::window::clipboard_set(&text);
        self.say("Copied. Paste it in a message to challenge someone to this deal.");
    }

    fn draw_win_panel(&self, b: &Board, m: Vec2) {
        let (sw, sh) = (b.right, screen_height());
        let u = b.ui;
        draw_rectangle(0.0, b.header_h, sw, sh - b.header_h - b.toolbar_h, DIM_SCREEN);
        let Area { x, y, w, h } = win_panel_area(b);
        rounded_rect(x, y, w, h, 16.0 * u, b.style.theme.panel);
        let title = if self.lesson {
            "You've got it!"
        } else if self.perfect() {
            "Perfect!"
        } else if self.game.practice() {
            "Well done!"
        } else if self.daily.is_some() {
            "Daily challenge done!"
        } else {
            "You won!"
        };
        b.text_fit(title, &Area { x, y: y + 20.0 * u, w, h: 50.0 * u }, 42.0 * u, HIGHLIGHT);
        // All the lines at one size: the one that suits the longest.
        let lines = self.win_lines();
        let widest = lines.iter().map(|l| b.text_size(l, 20.0 * u).width).fold(1.0, f32::max);
        let size = 20.0 * u * ((w - 32.0 * u) / widest).min(1.0);
        for (i, line) in lines.iter().enumerate() {
            let area = Area { x, y: y + (78.0 + 33.0 * i as f32) * u, w, h: 30.0 * u };
            b.text_centered(line, area.centre().x, area.centre().y, size, TEXT_LIGHT);
        }
        for (_, area, label) in self.win_buttons(b) {
            let theme = b.style.theme;
            let colour = if area.contains(m) { theme.button_hover } else { theme.button };
            rounded_rect(area.x, area.y, area.w, area.h, 8.0 * u, colour);
            b.text_fit(&label, &area, 18.0 * u, TEXT_LIGHT);
        }
    }

    fn win_lines(&self) -> Vec<String> {
        if self.lesson {
            return vec![
                "Real deals are longer, with four flips for each.".into(),
                "Par is the fewest flips that can win the deal.".into(),
                "Win at par for a perfect game.".into(),
            ];
        }
        let name = format!("{} #{}", self.game.deck().name(), self.seed);
        let used = flips_text(self.game.flips_used());
        let hints = match self.hints {
            0 => "No hints".to_string(),
            1 => "1 hint".to_string(),
            n => format!("{n} hints"),
        };
        let mut lines = vec![
            format!("{}: {} moves in {}", name, self.game.moves(), format_time(self.elapsed())),
            match self.par {
                Some(_) if self.perfect() => format!("{used}, the fewest this deal allows"),
                Some(par) if self.game.practice() => format!("Practice game: {used} (par is {par})"),
                None if self.game.practice() => format!("Practice game: {used}"),
                Some(par) => format!("{used} (par is {par})"),
                None => used,
            },
        ];
        lines.push(match self.daily {
            Some(_) if self.late && !self.game.practice() => format!("{hints}. Marked in the calendar."),
            Some(_) if !self.game.practice() => {
                let days = self.stats.daily_streak;
                format!("{hints}. Daily streak: {days} day{}", if days == 1 { "" } else { "s" })
            }
            _ => hints,
        });
        lines
    }
}

/// Where the panel after a win goes.
fn win_panel_area(b: &Board) -> Area {
    let (sw, sh, u) = (b.right, screen_height(), b.ui);
    let (w, h) = ((470.0 * u).min(sw - if touch() { 24.0 } else { 40.0 } * u), 306.0 * u);
    Area { x: (sw - w) / 2.0, y: (sh - h) / 2.0, w, h }
}

/// Where cards start when they're dealt: face down, just below the window.
fn dealt_from_below(b: &Board, placed: &HashMap<Key, Placed>) -> HashMap<Key, Placed> {
    let pos = vec2((screen_width() - b.cw) / 2.0, screen_height() + 10.0 * b.ui);
    placed.iter().map(|(k, p)| (*k, Placed { pos, face_up: false, ..*p })).collect()
}

/// The column that was turned over between two positions one move apart, if one was.
fn turned_between(before: &Capsize, after: &Capsize) -> Option<usize> {
    match move_between(before, after) {
        Some(GMove::Flip { pile }) => Some(pile),
        _ => None,
    }
}

/// The card with this key, wherever it is in the game.
fn card_of(game: &Capsize, k: Key) -> Card {
    game.piles().iter().flat_map(|p| p.iter()).find(|c| c.key() == k).copied().unwrap_or(Card {
        rank: k.1,
        suit: SUITS[k.0],
        face_up: true,
    })
}

/// Command-line option: `--seed N` replays a deal with the last deck played.
fn seed_option() -> Option<u64> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == "--seed").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok())
}

#[macroquad::main(window_conf)]
async fn main() {
    let font = load_ttf_font_from_bytes(FONT_BYTES).expect("the bundled font should load");
    let style = |s: &Settings| Style {
        theme: Theme::new(s.table),
        back: s.back,
        four_colour: s.four_colour,
        large_text: s.large_text,
        card_style: s.card_style,
    };
    {
        // Something to look at while the sounds and music are made (a moment, once).
        let (s, _) = settings::load();
        let blank = Capsize::new(s.deck, 1);
        let b = Board::new(&font, &blank, style(&s));
        clear_background(Theme::new(s.table).table);
        let line = Area { x: 0.0, y: screen_height() / 2.0 - 20.0 * b.ui, w: screen_width(), h: 40.0 * b.ui };
        b.text_fit("Shuffling the deck...", &line, 26.0 * b.ui, TEXT_LIGHT);
        next_frame().await;
    }
    let mut sounds = Sounds::load().await;
    let mut app = {
        let (s, _) = settings::load();
        let blank = Capsize::new(s.deck, 1);
        App::new(&Board::new(&font, &blank, style(&s)), seed_option())
    };
    app.sound_working = sounds.working;
    app.sound_status = sounds.status.clone();
    let mut screen = (screen_width(), screen_height());
    loop {
        if screen != (screen_width(), screen_height()) {
            screen = (screen_width(), screen_height());
            app.screen_changed();
        }
        let board = Board::new(&font, &app.game, app.style());
        app.update(&board, &mut sounds);
        // The game may have changed (a new deal or game): draw with a fresh layout.
        let board = Board::new(&font, &app.game, app.style());
        app.draw(&board);
        #[cfg(target_os = "android")]
        android::set_can_go_back(app.can_go_back());
        sounds.update_music(app.settings.music, app.settings.music_volume).await;
        next_frame().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_sizes_are_right() {
        let _ = make_icon(); // would panic if a size were wrong
        let ico = icon::ico_file(&[16, 32, 48, 256]);
        assert_eq!(&ico[0..4], &[0, 0, 1, 0]);
        assert_eq!(u16::from_le_bytes([ico[4], ico[5]]), 4);
    }

    // Cards in these tests are of one suit, and have the rank and place given.

    fn lying(cards: &[(u8, usize, usize)]) -> HashMap<Key, Placed> {
        let kind = PileKind::Tableau;
        cards
            .iter()
            .map(|&(rank, pile, z)| ((0, rank), Placed { pos: Vec2::ZERO, face_up: true, z, pile, kind }))
            .collect()
    }

    fn moving(rank: u8, pile: usize, z: usize, dur: f64) -> Anim {
        Anim {
            card: Card::new(rank, SUITS[0], true),
            from: Vec2::ZERO,
            to: Vec2::ZERO,
            from_face: true,
            start: 0.0,
            dur,
            z,
            pile,
            travels: true,
            turn: None,
            home: None,
        }
    }

    fn drawn(placed: &HashMap<Key, Placed>, anims: &[Anim], now: f64) -> Vec<u8> {
        stacking(placed, anims, now).iter().map(|(k, _)| k.1).collect()
    }

    #[test]
    fn a_card_that_landed_stays_above_a_later_one_that_goes_under_it() {
        let placed = lying(&[(1, 0, 0), (2, 0, 1), (3, 0, 2), (9, 1, 256)]);
        let anims = [moving(2, 0, 1, 0.4), moving(3, 0, 2, 0.2)];
        assert_eq!(drawn(&placed, &anims, 0.1), [2, 3]);
        assert_eq!(drawn(&placed, &anims, 0.3), [2, 3], "the 3 lies still, but on top of the 2");
        assert!(drawn(&placed, &anims, 0.5).is_empty());
    }

    #[test]
    fn a_travelling_card_is_above_a_shifting_column_and_later_landings_above_earlier() {
        let placed = lying(&[(1, 0, 0), (2, 1, 256), (3, 2, 512)]);
        let shifting = Anim { travels: false, ..moving(3, 2, 512, 0.5) };
        let anims = [moving(1, 0, 0, 0.4), moving(2, 1, 256, 0.3), shifting];
        assert_eq!(drawn(&placed, &anims, 0.1), [3, 2, 1]);
    }

    #[test]
    fn a_card_waiting_to_go_home_stays_on_top_of_its_column() {
        // The 1 is home already as far as the game knows, and the 5 is arriving in its place.
        let placed = lying(&[(4, 0, 0), (5, 0, 1), (6, 0, 2), (1, 7, 1792)]);
        let leg = Leg { from: Vec2::ZERO, to: Vec2::ZERO, start: 1.0, dur: 0.4, z: 1792, pile: 7 };
        let waiting = Anim { home: Some(leg), ..moving(1, 0, 1, 0.1) };
        let anims = [waiting, moving(5, 0, 1, 0.4), moving(6, 0, 2, 0.4)];
        for now in [0.05, 0.2, 0.39] {
            assert_eq!(drawn(&placed, &anims, now), [5, 6, 1]);
        }
        assert_eq!(drawn(&placed, &anims, 1.2), [1]);
    }

    #[test]
    fn a_column_turning_over_changes_order_halfway() {
        let placed = lying(&[(1, 0, 0), (2, 0, 1), (3, 0, 2)]);
        let anims = [1, 2, 3].map(|r| Anim { turn: Some(0.0), ..moving(r, 0, r as usize - 1, 0.4) });
        assert_eq!(drawn(&placed, &anims, 0.1), [3, 2, 1]);
        assert_eq!(drawn(&placed, &anims, 0.3), [1, 2, 3]);
    }
}
