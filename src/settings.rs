//! Settings, statistics and the saved game, kept in small text files:
//! %APPDATA%\MoBe Capsize on Windows, ~/Library/Application Support/MoBe Capsize on Mac,
//! ~/.config/MoBe Capsize on Linux, and the app's own storage on Android.

use mobe_capsize::game::{Deck, Level};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Animations {
    Full,
    Fast,
    Minimal,
}

impl Animations {
    pub fn name(self) -> &'static str {
        match self {
            Animations::Full => "full",
            Animations::Fast => "fast",
            Animations::Minimal => "minimal",
        }
    }

    /// How long moves take, compared with Full.
    pub fn speed(self) -> f64 {
        match self {
            Animations::Full => 1.0,
            Animations::Fast => 0.5,
            Animations::Minimal => 0.3,
        }
    }
}

/// How card faces are drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CardStyle {
    /// Like a real deck: pips, illustrated face cards, indices in two corners.
    Classic,
    /// One big suit symbol and a lettered frame: plain and easy to read when small.
    Simple,
    /// Very large rank and suit in the corner, for easier reading.
    LargeIndex,
}

impl CardStyle {
    pub fn name(self) -> &'static str {
        match self {
            CardStyle::Classic => "classic",
            CardStyle::Simple => "simple",
            CardStyle::LargeIndex => "large",
        }
    }

    pub fn from_name(name: &str) -> CardStyle {
        match name {
            "simple" => CardStyle::Simple,
            "large" => CardStyle::LargeIndex,
            _ => CardStyle::Classic,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub deck: Deck,
    pub level: Level,
    /// Deal practice games, with unlimited flips.
    pub practice: bool,
    /// Show in the header whether the current game can still be won.
    pub show_winnable: bool,
    pub auto_move: bool,
    pub sound: bool,
    pub music: bool,
    pub sound_volume: f32, // 0 to 1
    pub music_volume: f32, // 0 to 1
    pub animations: Animations,
    pub celebration: bool,
    pub table: usize,
    pub back: usize,
    pub four_colour: bool,
    pub large_text: bool,
    pub card_style: CardStyle,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            deck: Deck::Short,
            level: Level::Par(2),
            practice: false,
            show_winnable: true,
            auto_move: true,
            sound: true,
            music: true,
            sound_volume: 1.0,
            music_volume: 0.8,
            animations: Animations::Full,
            celebration: true,
            table: 0,
            back: 0,
            four_colour: false,
            large_text: false,
            // On a phone the cards are small, so their corners need to be large.
            card_style: if crate::board::touch() { CardStyle::LargeIndex } else { CardStyle::Classic },
        }
    }
}

/// Statistics for one deck.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GameStats {
    pub played: u32,
    pub won: u32,
    pub streak: u32,
    pub best_streak: u32,
    pub best_time: Option<u32>,
    pub best_moves: Option<u32>,
    pub perfect: u32, // games won at par
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub games: HashMap<Deck, GameStats>,
    pub daily_last: u32, // date of the last daily challenge won (yyyymmdd)
    pub daily_streak: u32,
    pub daily_best: u32,
    pub daily_wins: u32,
}

impl Stats {
    pub fn game(&mut self, v: Deck) -> &mut GameStats {
        self.games.entry(v).or_default()
    }

    pub fn get(&self, v: Deck) -> GameStats {
        self.games.get(&v).cloned().unwrap_or_default()
    }
}

fn on_off(b: bool) -> &'static str {
    if b {
        "on"
    } else {
        "off"
    }
}

/// Everything as text, for the file.
pub fn to_text(s: &Settings, st: &Stats) -> String {
    let mut out = String::from("# MoBe Capsize settings and statistics\n");
    for (k, v) in [
        ("deck", s.deck.key().to_string()),
        ("level", s.level.number().to_string()),
        ("practice", on_off(s.practice).to_string()),
        ("show_winnable", on_off(s.show_winnable).to_string()),
        ("auto_move", on_off(s.auto_move).to_string()),
        ("sound", on_off(s.sound).to_string()),
        ("music", on_off(s.music).to_string()),
        ("sound_volume", format!("{:.2}", s.sound_volume)),
        ("music_volume", format!("{:.2}", s.music_volume)),
        ("animations", s.animations.name().to_string()),
        ("celebration", on_off(s.celebration).to_string()),
        ("table", s.table.to_string()),
        ("back", s.back.to_string()),
        ("four_colour", on_off(s.four_colour).to_string()),
        ("large_text", on_off(s.large_text).to_string()),
        ("card_style", s.card_style.name().to_string()),
        ("daily_last", st.daily_last.to_string()),
        ("daily_streak", st.daily_streak.to_string()),
        ("daily_best", st.daily_best.to_string()),
        ("daily_wins", st.daily_wins.to_string()),
    ] {
        out.push_str(&format!("{}={}\n", k, v));
    }
    for v in Deck::ALL {
        let g = st.get(v);
        let opt = |x: Option<String>| x.unwrap_or_default();
        for (k, val) in [
            ("played", g.played.to_string()),
            ("won", g.won.to_string()),
            ("streak", g.streak.to_string()),
            ("best_streak", g.best_streak.to_string()),
            ("best_time", opt(g.best_time.map(|x| x.to_string()))),
            ("best_moves", opt(g.best_moves.map(|x| x.to_string()))),
            ("perfect", g.perfect.to_string()),
        ] {
            out.push_str(&format!("{}.{}={}\n", v.key(), k, val));
        }
    }
    out
}

/// Read the file. Unknown or damaged lines are ignored.
pub fn from_text(text: &str) -> (Settings, Stats) {
    let mut s = Settings::default();
    let mut st = Stats::default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        let on = v != "off";
        let (deck, field) = match k.split_once('.') {
            Some((g, f)) => match Deck::from_key(g) {
                Some(deck) => (Some(deck), f),
                None => continue,
            },
            None => (None, k),
        };
        if let Some(deck) = deck {
            set_game_stat(st.game(deck), field, v);
            continue;
        }
        match field {
            "deck" => s.deck = Deck::from_key(v).unwrap_or(Deck::Short),
            "level" => s.level = v.parse().ok().and_then(Level::from_number).unwrap_or(Level::Par(2)),
            "practice" => s.practice = v == "on",
            "show_winnable" => s.show_winnable = on,
            "auto_move" => s.auto_move = on,
            "sound" => s.sound = on,
            "music" => s.music = on,
            "sound_volume" => s.sound_volume = v.parse::<f32>().unwrap_or(1.0).clamp(0.0, 1.0),
            "music_volume" => s.music_volume = v.parse::<f32>().unwrap_or(0.8).clamp(0.0, 1.0),
            "animations" => {
                s.animations = match v {
                    "fast" => Animations::Fast,
                    "minimal" => Animations::Minimal,
                    _ => Animations::Full,
                }
            }
            "celebration" => s.celebration = on,
            "table" => s.table = v.parse().unwrap_or(0),
            "back" => s.back = v.parse().unwrap_or(0),
            "four_colour" => s.four_colour = on,
            "large_text" => s.large_text = on,
            "card_style" => s.card_style = CardStyle::from_name(v),
            "daily_last" => st.daily_last = v.parse().unwrap_or(0),
            "daily_streak" => st.daily_streak = v.parse().unwrap_or(0),
            "daily_best" => st.daily_best = v.parse().unwrap_or(0),
            "daily_wins" => st.daily_wins = v.parse().unwrap_or(0),
            _ => {}
        }
    }
    (s, st)
}

fn set_game_stat(g: &mut GameStats, field: &str, v: &str) {
    match field {
        "played" => g.played = v.parse().unwrap_or(0),
        "won" => g.won = v.parse().unwrap_or(0),
        "streak" => g.streak = v.parse().unwrap_or(0),
        "best_streak" => g.best_streak = v.parse().unwrap_or(0),
        "best_time" => g.best_time = v.parse().ok(),
        "best_moves" => g.best_moves = v.parse().ok(),
        "perfect" => g.perfect = v.parse().unwrap_or(0),
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Files
// ---------------------------------------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
fn folder() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    if let Some(p) = std::env::var_os("CAPSIZE_DIR") {
        return Some(PathBuf::from(p));
    }
    let home = || std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library").join("Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| home().map(|h| h.join(".config")))
    };
    base.map(|b| b.join("MoBe Capsize"))
}

fn read(name: &str) -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::read_to_string(folder()?.join(name)).ok()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = name;
        None
    }
}

fn write(name: &str, text: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = folder() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join(name), text);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (name, text);
}

fn remove(name: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = folder() {
        let _ = std::fs::remove_file(dir.join(name));
    }
    #[cfg(target_arch = "wasm32")]
    let _ = name;
}

pub fn load() -> (Settings, Stats) {
    read("stats.txt").map(|t| from_text(&t)).unwrap_or_default()
}

pub fn save(s: &Settings, st: &Stats) {
    write("stats.txt", &to_text(s, st));
}

pub fn write_sound_check(status: &str) {
    write("sound-check.txt", &format!("{}\n", status));
}

/// The game in progress, so it can be picked up next time.
pub fn save_game(text: &str) {
    write("current-game.txt", text);
}

pub fn load_game() -> Option<String> {
    read("current-game.txt")
}

pub fn clear_game() {
    remove("current-game.txt");
}

// ---------------------------------------------------------------------------
// Dates, for the daily challenge
// ---------------------------------------------------------------------------

/// Today's date on this computer, as a number like 20261211.
pub fn today() -> u32 {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemTime {
            year: u16,
            month: u16,
            day_of_week: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            millis: u16,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetLocalTime(time: *mut SystemTime);
        }
        let mut t = SystemTime { year: 0, month: 0, day_of_week: 0, day: 0, hour: 0, minute: 0, second: 0, millis: 0 };
        // SAFETY: fills in the structure it is given.
        unsafe { GetLocalTime(&mut t) };
        t.year as u32 * 10_000 + t.month as u32 * 100 + t.day as u32
    }
    #[cfg(target_os = "android")]
    {
        extern "C" {
            fn time(now: *mut std::ffi::c_long) -> std::ffi::c_long;
            fn localtime_r(time: *const std::ffi::c_long, out: *mut [i32; 32]) -> *mut [i32; 32];
        }
        // The C library's `struct tm` starts with seconds, minutes, hours, day, month and
        // year as 32-bit numbers, and is well under 128 bytes long.
        let mut t = [0i32; 32];
        // SAFETY: both only fill in what they are given.
        unsafe {
            let now = time(std::ptr::null_mut());
            localtime_r(&now, &mut t);
        }
        (t[5] + 1900) as u32 * 10_000 + (t[4] + 1) as u32 * 100 + t[3] as u32
    }
    #[cfg(not(any(windows, target_os = "android")))]
    {
        // Elsewhere: the date in UTC.
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        from_days((secs / 86_400) as i64)
    }
}

/// Days since 1970-01-01 to a yyyymmdd date (Howard Hinnant's method).
pub fn from_days(z: i64) -> u32 {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y * 10_000 + m * 100 + d) as u32
}

/// A yyyymmdd date to days since 1970-01-01.
pub fn to_days(date: u32) -> i64 {
    let (y, m, d) = ((date / 10_000) as i64, ((date / 100) % 100) as i64, (date % 100) as i64);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// "Dec 11" for 20261211.
pub fn short_date(date: u32) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let m = ((date / 100) % 100).clamp(1, 12) as usize;
    format!("{} {}", MONTHS[m - 1], date % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_survives_saving() {
        let s = Settings {
            deck: Deck::Full,
            level: Level::Par(4),
            practice: true,
            show_winnable: false,
            music_volume: 0.35,
            animations: Animations::Fast,
            table: 3,
            back: 2,
            four_colour: true,
            card_style: CardStyle::LargeIndex,
            ..Default::default()
        };
        let mut st = Stats::default();
        *st.game(Deck::Full) = GameStats {
            played: 5,
            won: 4,
            streak: 2,
            best_streak: 3,
            best_time: Some(200),
            best_moves: Some(90),
            perfect: 3,
        };
        st.daily_last = 20261211;
        st.daily_streak = 4;
        let (s2, st2) = from_text(&to_text(&s, &st));
        assert_eq!(s2, s);
        assert_eq!(st2.get(Deck::Full), st.get(Deck::Full));
        assert_eq!((st2.daily_last, st2.daily_streak), (20261211, 4));
    }

    #[test]
    fn damaged_lines_are_ignored() {
        let (s, _) = from_text("deck=huge\nlevel=9\nnonsense\nsound=off\n");
        assert_eq!((s.deck, s.level, s.sound), (Deck::Short, Level::Par(2), false));
    }

    #[test]
    fn dates() {
        assert_eq!(from_days(0), 19700101);
        assert_eq!(from_days(to_days(20261211)), 20261211);
        assert_eq!(to_days(20270101) - to_days(20261231), 1);
        assert_eq!(to_days(20240301) - to_days(20240228), 2, "leap year");
        assert_eq!(short_date(20261211), "Dec 11");
    }
}
