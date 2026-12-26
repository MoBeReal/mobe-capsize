//! The game's version, and updating to a newer one from its releases on GitHub.
//!
//! What is here is the same everywhere: reading what GitHub says, and what the player is
//! told. The internet and the installing are in src/windows.rs and src/android.rs, which
//! report back through `tell`. Other systems have no releases, so nothing is looked for.

use std::sync::Mutex;
use std::time::{Duration, SystemTime};

/// This version, from Cargo.toml. (The library's: the Android app's own is always 0.0.0.)
pub const VERSION: &str = mobe_capsize::VERSION;

/// A small file in the latest release, with its version and the size of the file for each
/// system. It's added once all the files are there. (GitHub's own service for this question
/// refuses to answer when too many people behind one address ask.)
const LATEST: &str = "https://github.com/MoBeReal/mobe-capsize/releases/latest/download/latest.txt";
const DOWNLOADS: &str = "https://github.com/MoBeReal/mobe-capsize/releases/download";
const PAGE: &str = "https://github.com/MoBeReal/mobe-capsize/releases/latest";

/// While the game stays open, it looks again after this long.
const LOOK_AGAIN: Duration = Duration::from_secs(24 * 60 * 60);

#[cfg(target_os = "android")]
use crate::android as system;
#[cfg(windows)]
use crate::windows as system;

/// Everywhere else.
#[cfg(not(any(windows, target_os = "android")))]
mod system {
    pub const FILE_END: Option<&str> = None;
    pub fn look(_url: &str) {}
    pub fn install(_url: String, _size: u64) {}
    pub fn open_page(_url: &str) {}
    pub fn restart() -> bool {
        false
    }
}

/// Whether this system has releases to update to.
pub fn supported() -> bool {
    system::FILE_END.is_some()
}

/// A release that can be installed here.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    url: String,
    size: u64,
}

/// What the internet and the installing have to say.
#[allow(dead_code)] // no system uses them all
#[derive(Debug, PartialEq)]
pub enum News {
    /// What latest.txt says, or nothing if it couldn't be reached.
    Latest(Option<String>),
    /// How much of the download is in, from 0 to 1.
    Progress(f32),
    /// The download is complete. On Android, the system now asks the player.
    Installing,
    /// The new version is in place, and only has to be started.
    Ready,
    /// The player said no to Android's question.
    Cancelled,
    Failed(String),
}

static NEWS: Mutex<Vec<News>> = Mutex::new(Vec::new());

/// Pass on news, from any thread.
#[cfg_attr(not(any(windows, target_os = "android")), allow(dead_code))]
pub fn tell(news: News) {
    NEWS.lock().unwrap_or_else(|e| e.into_inner()).push(news);
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Nothing has been looked for yet.
    Unknown,
    Looking,
    UpToDate,
    Unreachable,
    Available,
    Downloading(f32),
    Installing,
    /// Installed, for the next time the game starts.
    Ready,
    Failed(String),
}

/// What the game should do about the latest news.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// There is a newer version.
    Found,
    /// The new version is in place.
    Ready,
}

pub struct Updates {
    pub state: State,
    pub release: Option<Release>,
    looked: Option<SystemTime>,
}

impl Updates {
    pub fn new() -> Updates {
        Updates { state: State::Unknown, release: None, looked: None }
    }

    /// Look for a newer version, unless that or an update is already going on.
    pub fn look(&mut self) {
        if supported() && !self.busy() {
            self.state = State::Looking;
            self.looked = Some(SystemTime::now());
            system::look(LATEST);
        }
    }

    /// Whether it's time to look without being asked: at the start, and then once a day.
    pub fn due(&self) -> bool {
        let recent = |at: SystemTime| at.elapsed().is_ok_and(|t| t < LOOK_AGAIN);
        supported() && self.release.is_none() && !self.looked.is_some_and(recent)
    }

    fn busy(&self) -> bool {
        matches!(self.state, State::Looking | State::Downloading(_) | State::Installing | State::Ready)
    }

    /// Download the new version and put it in place.
    pub fn install(&mut self) {
        // (Android's question can be left without an answer, so it can be asked again.)
        if self.busy() && self.state != State::Installing {
            return;
        }
        if let Some(release) = &self.release {
            self.state = State::Downloading(0.0);
            system::install(release.url.clone(), release.size);
        }
    }

    /// The news since the last time.
    pub fn catch_up(&mut self) -> Option<Outcome> {
        let news = std::mem::take(&mut *NEWS.lock().unwrap_or_else(|e| e.into_inner()));
        news.into_iter().filter_map(|n| self.hear(n)).last()
    }

    fn hear(&mut self, news: News) -> Option<Outcome> {
        self.state = match news {
            News::Latest(None) => State::Unreachable,
            News::Latest(Some(text)) => {
                self.release = system::FILE_END.and_then(|end| newer_release(&text, VERSION, end));
                if self.release.is_some() {
                    State::Available
                } else if latest_version(&text).is_some() {
                    State::UpToDate
                } else {
                    State::Unreachable // not GitHub's answer: a hotel's sign-in page, say
                }
            }
            News::Progress(part) => State::Downloading(part),
            News::Installing => State::Installing,
            News::Ready => State::Ready,
            News::Cancelled => State::Available,
            News::Failed(why) => State::Failed(why),
        };
        match self.state {
            State::Available if self.looked.is_some() => Some(Outcome::Found),
            State::Ready => Some(Outcome::Ready),
            _ => None,
        }
    }
}

/// Start the new version. If that works, this one should close.
pub fn restart() -> bool {
    system::restart()
}

/// Show the latest release in the browser.
pub fn open_page() {
    system::open_page(PAGE);
}

/// "0.6.0" as numbers, which compare as versions do.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|n| n.parse().ok());
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(numbers)
}

/// The version in latest.txt, or nothing if this is something else.
fn latest_version(text: &str) -> Option<&str> {
    value(text, "version").filter(|v| numbers(v).is_some())
}

fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().filter_map(|line| line.split_once('=')).find(|(k, _)| k.trim() == key).map(|(_, v)| v.trim())
}

/// The latest release, if it's newer than `current` and has a file for this system.
fn newer_release(text: &str, current: &str, file_end: &str) -> Option<Release> {
    let version = latest_version(text)?;
    if numbers(version)? <= numbers(current)? {
        return None;
    }
    let size = value(text, file_end)?.parse().ok()?;
    let url = format!("{DOWNLOADS}/v{version}/MoBeCapsize-v{version}-{file_end}");
    Some(Release { version: version.to_string(), url, size })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As .github/workflows/build.yml writes it.
    const LATEST: &str = "version=0.10.0\nwindows-x64.exe=2860544\nandroid.apk=2216767\n";

    #[test]
    fn this_version_is_a_release_number() {
        assert!(numbers(VERSION).is_some_and(|n| n > [0, 6, 0]), "{VERSION}");
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(numbers("0.10.0") > numbers("0.9.3"));
        assert!(numbers("1.0.0") > numbers("0.99.99"));
        for nonsense in ["", "1.2", "1.2.3.4", "0.7.0-beta", "a.b.c"] {
            assert_eq!(numbers(nonsense), None, "{nonsense}");
        }
    }

    #[test]
    fn finds_the_file_for_each_system() {
        let exe = newer_release(LATEST, "0.9.0", "windows-x64.exe").unwrap();
        assert_eq!((exe.version.as_str(), exe.size), ("0.10.0", 2860544));
        assert_eq!(
            exe.url,
            "https://github.com/MoBeReal/mobe-capsize/releases/download/v0.10.0/MoBeCapsize-v0.10.0-windows-x64.exe"
        );
        assert_eq!(newer_release(LATEST, "0.9.0", "android.apk").unwrap().size, 2216767);
    }

    #[test]
    fn only_newer_releases_with_a_file_count() {
        for (current, end) in [("0.10.0", "android.apk"), ("0.11.0", "android.apk"), ("0.9.0", "mac.zip")] {
            assert_eq!(newer_release(LATEST, current, end), None, "{current} {end}");
        }
    }

    #[test]
    fn other_answers_are_not_releases() {
        for other in ["", "Not Found", "<html lang=en>Sign in</html>", "version=soon"] {
            assert_eq!(latest_version(other), None, "{other}");
        }
    }
}
