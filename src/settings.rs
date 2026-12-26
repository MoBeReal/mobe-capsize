//! Settings, statistics and the saved game, kept in small text files:
//! %APPDATA%\MoBe Capsize on Windows, ~/Library/Application Support/MoBe Capsize on Mac,
//! ~/.config/MoBe Capsize on Linux, and the app's own storage on Android.

use mobe_capsize::game::{Deck, Level};
use std::collections::{BTreeSet, HashMap};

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
    /// On a phone or tablet: Classic if the cards are large enough for it, or else Large
    /// index (`style_for` in src/board.rs).
    Auto,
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
            CardStyle::Auto => "auto",
            CardStyle::Classic => "classic",
            CardStyle::Simple => "simple",
            CardStyle::LargeIndex => "large",
        }
    }

    pub fn from_name(name: &str) -> CardStyle {
        match name {
            "auto" => CardStyle::Auto,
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
    /// Look for a newer version when the game starts.
    pub updates: bool,
    /// The last new version the player was told about, so that it's only offered once.
    pub update_seen: String,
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
            card_style: if crate::board::touch() { CardStyle::Auto } else { CardStyle::Classic },
            updates: true,
            update_seen: String::new(),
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
    pub perfect: u32,       // games won at par
    pub no_hints: u32,      // games won without a hint
    pub levels: [Tally; 5], // by par, from 0 to 4 flips
}

/// Games of one level. Counted since version 0.5, so older games are missing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub played: u32,
    pub won: u32,
}

impl GameStats {
    /// The tally for a deal's level (none if it can't be won).
    pub fn level(&mut self, par: Option<u8>) -> Option<&mut Tally> {
        self.levels.get_mut(par? as usize)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    pub games: HashMap<Deck, GameStats>,
    pub daily_last: u32, // date of the last daily challenge won on its day (yyyymmdd)
    pub daily_streak: u32,
    pub daily_best: u32,
    pub daily_wins: u32,
    pub daily_won: BTreeSet<u32>, // the dates of the challenges won, on the day or later
}

/// The first daily challenge in the calendar: the month the game came out.
pub const FIRST_DAILY: u32 = 20261201;

impl Stats {
    pub fn game(&mut self, v: Deck) -> &mut GameStats {
        self.games.entry(v).or_default()
    }

    pub fn get(&self, v: Deck) -> GameStats {
        self.games.get(&v).cloned().unwrap_or_default()
    }

    /// A daily challenge was won. One from an earlier day (`late`) fills in the calendar,
    /// but the streak only counts challenges won on their own day.
    pub fn win_daily(&mut self, date: u32, late: bool) {
        if self.daily_won.insert(date) {
            self.daily_wins += 1;
        }
        if !late && self.daily_last < date {
            let yesterday = from_days(to_days(date) - 1);
            self.daily_streak = if self.daily_last == yesterday { self.daily_streak + 1 } else { 1 };
            self.daily_best = self.daily_best.max(self.daily_streak);
            self.daily_last = date;
        }
    }
}

fn on_off(b: bool) -> &'static str {
    if b {
        "on"
    } else {
        "off"
    }
}

/// Numbers with commas between them.
fn join<T: ToString>(numbers: impl Iterator<Item = T>) -> String {
    numbers.map(|n| n.to_string()).collect::<Vec<_>>().join(",")
}

fn split(text: &str) -> impl Iterator<Item = u32> + '_ {
    text.split(',').map(|n| n.trim().parse().unwrap_or(0))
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
        ("cards", s.card_style.name().to_string()),
        ("updates", on_off(s.updates).to_string()),
        ("update_seen", s.update_seen.clone()),
        ("daily_last", st.daily_last.to_string()),
        ("daily_streak", st.daily_streak.to_string()),
        ("daily_best", st.daily_best.to_string()),
        ("daily_wins", st.daily_wins.to_string()),
        ("daily_won", join(st.daily_won.iter())),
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
            ("no_hints", g.no_hints.to_string()),
            ("level_played", join(g.levels.iter().map(|t| t.played))),
            ("level_won", join(g.levels.iter().map(|t| t.won))),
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
            "cards" => s.card_style = CardStyle::from_name(v),
            "card_style" => s.card_style = older_card_style(v, crate::board::touch()),
            "updates" => s.updates = on,
            "update_seen" => s.update_seen = v.to_string(),
            "daily_last" => st.daily_last = v.parse().unwrap_or(0),
            "daily_streak" => st.daily_streak = v.parse().unwrap_or(0),
            "daily_best" => st.daily_best = v.parse().unwrap_or(0),
            "daily_wins" => st.daily_wins = v.parse().unwrap_or(0),
            "daily_won" => st.daily_won = split(v).filter(|d| *d > 0).collect(),
            _ => {}
        }
    }
    if st.daily_won.is_empty() && st.daily_last > 0 {
        // From before version 0.5: the last streak shows which days were won.
        let last = to_days(st.daily_last);
        st.daily_won = (0..st.daily_streak.clamp(1, 1000) as i64).map(|i| from_days(last - i)).collect();
    }
    (s, st)
}

/// The card style in a file from before version 0.6. Large was what every phone and tablet
/// started with then, so there it doesn't mean that somebody chose it.
fn older_card_style(name: &str, touch: bool) -> CardStyle {
    match CardStyle::from_name(name) {
        CardStyle::LargeIndex if touch => CardStyle::Auto,
        chosen => chosen,
    }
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
        "no_hints" => g.no_hints = v.parse().unwrap_or(0),
        "level_played" => g.levels.iter_mut().zip(split(v)).for_each(|(t, n)| t.played = n),
        "level_won" => g.levels.iter_mut().zip(split(v)).for_each(|(t, n)| t.won = n),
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
        // Written beside the old file first, so that being closed halfway can't damage it.
        let part = dir.join(format!("{name}.new"));
        if std::fs::write(&part, text).is_err() || std::fs::rename(&part, dir.join(name)).is_err() {
            let _ = std::fs::write(dir.join(name), text);
            let _ = std::fs::remove_file(&part);
        }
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

/// Whether the game has never been played here: nothing has been kept yet.
pub fn first_time() -> bool {
    cfg!(not(target_arch = "wasm32")) && read("stats.txt").is_none() && read("current-game.txt").is_none()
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

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn month_name(date: u32) -> &'static str {
    MONTHS[((date / 100) % 100).clamp(1, 12) as usize - 1]
}

/// "Dec 11" for 20261211.
pub fn short_date(date: u32) -> String {
    format!("{} {}", &month_name(date)[..3], date % 100)
}

/// "December 2026" for any day in it.
pub fn month_title(date: u32) -> String {
    format!("{} {}", month_name(date), date / 10_000)
}

/// The first day of a date's month.
pub fn month_start(date: u32) -> u32 {
    date / 100 * 100 + 1
}

/// The first day of the month before or after.
pub fn next_month(date: u32, back: bool) -> u32 {
    let first = to_days(month_start(date));
    month_start(from_days(if back { first - 1 } else { first + 31 }))
}

/// The day of the week: 0 for Monday to 6 for Sunday.
pub fn weekday(date: u32) -> usize {
    (to_days(date) + 3).rem_euclid(7) as usize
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
            updates: false,
            update_seen: "0.8.0".to_string(),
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
            no_hints: 2,
            levels: [(0, 0), (2, 2), (3, 2), (0, 0), (0, 0)].map(|(played, won)| Tally { played, won }),
        };
        st.daily_last = 20261211;
        st.daily_streak = 4;
        st.daily_won = BTreeSet::from([20261202, 20261211]);
        let (s2, st2) = from_text(&to_text(&s, &st));
        assert_eq!(s2, s);
        assert_eq!(st2.get(Deck::Full), st.get(Deck::Full));
        assert_eq!((st2.daily_last, st2.daily_streak), (20261211, 4));
        assert_eq!(st2.daily_won, st.daily_won);
    }

    #[test]
    fn damaged_lines_are_ignored() {
        let (s, _) = from_text("deck=huge\nlevel=9\nnonsense\nsound=off\n");
        assert_eq!((s.deck, s.level, s.sound), (Deck::Short, Level::Par(2), false));
    }

    #[test]
    fn card_styles_from_older_files() {
        assert_eq!(older_card_style("large", true), CardStyle::Auto);
        assert_eq!(older_card_style("large", false), CardStyle::LargeIndex);
        assert_eq!(older_card_style("simple", true), CardStyle::Simple);
        assert_eq!(from_text("cards=large\n").0.card_style, CardStyle::LargeIndex);
    }

    #[test]
    fn dates() {
        assert_eq!(from_days(0), 19700101);
        assert_eq!(from_days(to_days(20261211)), 20261211);
        assert_eq!(to_days(20270101) - to_days(20261231), 1);
        assert_eq!(to_days(20240301) - to_days(20240228), 2, "leap year");
        assert_eq!(short_date(20261211), "Dec 11");
    }

    #[test]
    fn months_and_weekdays() {
        assert_eq!(weekday(20261226), 5, "a Saturday");
        assert_eq!(weekday(20270104), 0, "a Monday");
        assert_eq!((next_month(20261226, false), next_month(20261226, true)), (20270101, 20261101));
        assert_eq!((next_month(20270131, false), next_month(20270301, true)), (20270201, 20270201));
        assert_eq!(month_title(20261226), "December 2026");
    }

    #[test]
    fn late_challenges_leave_the_streak_alone() {
        let mut st = Stats::default();
        st.win_daily(20261224, false);
        st.win_daily(20261225, false);
        assert_eq!((st.daily_streak, st.daily_wins), (2, 2));
        st.win_daily(20261220, true);
        st.win_daily(20261220, true); // again: nothing new
        assert_eq!((st.daily_streak, st.daily_wins, st.daily_last), (2, 3, 20261225));
        st.win_daily(20261226, false);
        st.win_daily(20261226, false);
        assert_eq!((st.daily_streak, st.daily_best, st.daily_wins), (3, 3, 4));
        st.win_daily(20261228, false);
        assert_eq!((st.daily_streak, st.daily_best), (1, 3));
    }

    #[test]
    fn older_files_still_show_the_last_streak() {
        let (_, st) = from_text("daily_last=20270101\ndaily_streak=3\ndaily_best=3\ndaily_wins=7\n");
        assert_eq!(st.daily_won, BTreeSet::from([20261230, 20261231, 20270101]));
        assert_eq!(st.daily_wins, 7);
    }
}
