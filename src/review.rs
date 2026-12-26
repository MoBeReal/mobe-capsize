//! Looking back over a game: which moves cost a flip or the win, and what would have been
//! better. A game or its best solution can be stepped through on the table.

use crate::board::{tall, touch, wide, Area, Board};
use crate::draw::*;
use crate::effects::{CascadeState, Fx};
use crate::sound::Sfx;
use crate::{App, Order, Panel, HINT_TIME};
use macroquad::prelude::*;
use mobe_capsize::game::{flips_text, move_between, Capsize, GMove};
use mobe_capsize::solver::{self, Cost, Review};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

/// The most costly moves the panel has room for.
pub const MOST_SHOWN: usize = 5;

/// While the best solution plays: how long each move is pointed out before it's made, and
/// the rest after it.
const POINT_TIME: f64 = 0.65;
const REST_TIME: f64 = 0.75;

/// A review of the current game, worked out in the background.
pub struct Report {
    /// Every position of the game, in order.
    line: Vec<Capsize>,
    result: Option<Review>,
    rx: mpsc::Receiver<Review>,
    stop: Arc<AtomicBool>,
}

impl Drop for Report {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Stepping through positions on the table. The game being played waits meanwhile.
pub struct Viewer {
    line: Vec<Capsize>,
    at: usize,
    /// The game to come back to.
    real: Capsize,
    /// The best solution, or else the player's own game.
    best: bool,
    playing: bool,
    /// While playing: when the next thing happens, and whether that's making the move that
    /// is being pointed out.
    due: f64,
    pointed: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Key {
    Back,
    Play,
    Forward,
    /// Go on from this position in the player's own game.
    Resume,
    Done,
}

/// The positions of the current attempt: since the deal was last restarted.
fn attempt(history: &[Capsize], game: &Capsize) -> Vec<Capsize> {
    let mut line: Vec<Capsize> = history.iter().chain([game]).cloned().collect();
    let start = line.iter().rposition(|g| g.moves() == 0).unwrap_or(0);
    line.split_off(start)
}

/// A move in words: "5♥ onto 6♥".
fn describe(game: &Capsize, mv: GMove) -> String {
    let piles = game.piles();
    let name = |c: &mobe_capsize::Card| {
        let suit = ['♠', '♥', '♦', '♣'][c.suit.index()];
        format!("{}{suit}", c.rank_str())
    };
    match mv {
        GMove::Flip { pile } => format!("turning over column {}", pile + 1 - mobe_capsize::game::COLS),
        GMove::Cards { from, start, to } => {
            let card = piles[from].get(start).map(name).unwrap_or_default();
            match piles[to].last() {
                _ if to < mobe_capsize::game::COLS => format!("{card} home"),
                Some(onto) => format!("{card} onto {}", name(onto)),
                None => format!("{card} to an empty column"),
            }
        }
    }
}

impl App {
    /// Open the review of the game so far.
    pub fn open_review(&mut self) {
        if self.lesson || (self.game.moves() == 0 && self.history.is_empty()) {
            self.panel = Panel::None;
            self.say(if self.lesson {
                "There's nothing to review in the guided game."
            } else {
                "No moves to review yet."
            });
            return;
        }
        let line = attempt(&self.history, &self.game);
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (work, stopped) = (line.clone(), stop.clone());
        std::thread::spawn(move || {
            if let Some(review) = solver::review(&work, &stopped) {
                let _ = tx.send(review);
            }
        });
        self.review = Some(Report { line, result: None, rx, stop });
        self.panel = Panel::Review;
    }

    pub fn check_review(&mut self) {
        if let Some(report) = &mut self.review {
            if report.result.is_none() {
                report.result = report.rx.try_recv().ok();
            }
        }
    }

    /// Whether watching the solution now would help win this game.
    pub fn watching_counts(&self) -> bool {
        !self.recorded && !self.game.practice() && !self.game.is_won()
    }

    /// For the panel: a summary, a line for each costly move, and whether there's a solution
    /// to watch.
    pub fn review_text(&self) -> (String, Vec<String>, bool) {
        let Some(report) = &self.review else { return Default::default() };
        let Some(review) = &report.result else {
            return ("Looking through your moves...".into(), Vec::new(), false);
        };
        let won = self.game.is_won();
        let used = flips_text(self.game.flips_used());
        let par = self.par.map_or(String::new(), |par| format!(" Par is {par}."));
        let mut summary = match (won, review.winnable, review.best.is_some()) {
            (true, _, _) => format!("You won with {used}.{par}"),
            (_, true, _) => format!("This game can still be won. You've used {used} so far.{par}"),
            (_, _, true) => "This game can't be won any more.".to_string(),
            _ => "This deal can't be won, whatever you do.".to_string(),
        };
        if review.slips.is_empty() && review.best.is_some() {
            summary.push_str(if won { " Not one move was wasted." } else { " No move has cost you anything." });
        }
        let slips = review.slips.iter().map(|slip| {
            let (before, after) = (&report.line[slip.step], &report.line[slip.step + 1]);
            let cost = match slip.cost {
                Cost::Win => "lost the win".to_string(),
                Cost::Flips(1) => "cost an extra flip".to_string(),
                Cost::Flips(n) => format!("cost {n} extra flips"),
            };
            let mv = move_between(before, after).map_or(String::new(), |m| format!(", {},", describe(before, m)));
            let better = slip.better.map_or(String::new(), |m| format!(" Better: {}.", describe(before, m)));
            format!("Move {}{mv} {cost}.{better}", after.moves())
        });
        (summary, slips.collect(), review.best.is_some())
    }

    pub fn watch_best(&mut self) {
        let best = self.review.as_ref().and_then(|r| r.result.as_ref()?.best.clone());
        let Some(line) = best else { return };
        if self.watching_counts() {
            self.hints += 1;
            self.save_current();
        }
        self.view(line, 0, true);
    }

    /// Show a costly move of the player's own game, just before it was made.
    pub fn show_slip(&mut self, i: usize) {
        let Some(report) = &self.review else { return };
        let Some(slip) = report.result.as_ref().and_then(|r| r.slips.get(i)) else { return };
        let (line, at) = (report.line.clone(), slip.step);
        self.view(line, at, false);
    }

    fn view(&mut self, line: Vec<Capsize>, at: usize, best: bool) {
        self.panel = Panel::None;
        self.message.clear();
        self.anims.clear();
        self.effects.clear();
        self.home_effects.clear();
        self.undo_alert = None;
        self.hint = None;
        self.selected = None;
        self.keyboard = false;
        self.cascade = CascadeState::NotStarted;
        let real = std::mem::replace(&mut self.game, line[at].clone());
        let due = get_time() + REST_TIME;
        self.viewer = Some(Viewer { line, at, real, best, playing: best, due, pointed: false });
    }

    /// Back to the game itself, and to the review.
    fn close_viewer(&mut self) {
        let Some(viewer) = self.viewer.take() else { return };
        self.game = viewer.real;
        self.anims.clear();
        self.effects.clear();
        self.home_effects.clear();
        self.hint = None;
        // No second celebration for a game that was already won.
        self.cascade = if self.game.is_won() { CascadeState::Done } else { CascadeState::NotStarted };
        self.panel = Panel::Review;
    }

    /// Take the player's own game back to the position shown, as that many Undos would.
    fn resume_from_here(&mut self) {
        let Some(undos) = self.viewer.as_ref().map(|v| v.line.len() - 1 - v.at) else { return };
        self.close_viewer();
        self.panel = Panel::None;
        for _ in 0..undos {
            let Some(previous) = self.history.pop() else { break };
            self.redo.push(std::mem::replace(&mut self.game, previous));
        }
        self.after_change();
        self.say("Carry on from here. Redo brings your moves back.");
    }

    /// Move one position forward or back.
    fn step_viewer(&mut self, b: &Board, forward: bool) {
        let Some(viewer) = &self.viewer else { return };
        let to = if forward { viewer.at + 1 } else { viewer.at.wrapping_sub(1) };
        let Some(target) = viewer.line.get(to).cloned() else { return };
        let before = self.visual_placements(b);
        let mv = if forward { move_between(&self.game, &target) } else { move_between(&target, &self.game) };
        if let Some(GMove::Flip { pile }) = mv {
            self.turning = Some(pile);
            self.sfx(Sfx::Flip, 0.8);
        }
        if let (true, Some(mv)) = (forward, mv) {
            // Make the move, so that cards then go home one by one.
            if self.game.apply(mv).is_ok() && self.game.layout_key() != target.layout_key() {
                self.send_home(b);
            }
        }
        self.game = target;
        self.hint = None;
        self.start_anims(&before, b, Order::Normal, 0.0, if forward { Fx::Full } else { Fx::Quiet });
        if let Some(viewer) = &mut self.viewer {
            viewer.at = to;
            viewer.pointed = false;
        }
    }

    pub fn update_viewer(&mut self, b: &Board, m: Vec2) {
        let mut key = None;
        for (code, k) in [
            (KeyCode::Left, Key::Back),
            (KeyCode::Right, Key::Forward),
            (KeyCode::Space, Key::Play),
            (KeyCode::Escape, Key::Done),
            (KeyCode::Back, Key::Done),
            (KeyCode::Enter, Key::Done),
        ] {
            if is_key_pressed(code) {
                key = Some(k);
            }
        }
        if is_mouse_button_pressed(MouseButton::Left) {
            if let Some((button, _, _)) = self.buttons(b).into_iter().find(|(_, area, _)| area.contains(m)) {
                self.press(b, button);
            }
            key = self.viewer_keys(b).into_iter().find(|(_, area, _)| area.contains(m)).map(|(k, _, _)| k);
            if key.is_some() {
                self.sfx(Sfx::Click, 0.8);
            }
        }
        let now = get_time();
        let speed = self.settings.animations.speed();
        match key {
            Some(Key::Done) => return self.close_viewer(),
            Some(Key::Resume) => return self.resume_from_here(),
            Some(k @ (Key::Back | Key::Forward)) => {
                if let Some(v) = &mut self.viewer {
                    v.playing = false;
                }
                self.step_viewer(b, k == Key::Forward);
            }
            Some(Key::Play) => {
                let Some(v) = &mut self.viewer else { return };
                v.playing = !v.playing;
                (v.due, v.pointed) = (now, false);
                if v.playing && v.at + 1 == v.line.len() {
                    // From the end, start again.
                    v.at = 0;
                    self.game = v.line[0].clone();
                    self.anims.clear();
                    self.home_effects.clear();
                }
            }
            None => {}
        }
        let Some(v) = &mut self.viewer else { return };
        let next = v.line.get(v.at + 1).and_then(|next| move_between(&v.line[v.at], next));
        let last = v.at + 1 >= v.line.len();
        if !v.playing {
            // Standing still: keep pointing at the move that comes next.
            if self.anims.is_empty() && self.hint.is_none_or(|(_, at)| now - at >= HINT_TIME) {
                self.hint = next.map(|mv| (mv, now));
            }
        } else if last {
            v.playing = false;
        } else if now >= v.due && (v.pointed || self.anims.is_empty()) {
            if v.pointed {
                v.due = now + REST_TIME * speed;
                self.step_viewer(b, true);
            } else {
                v.pointed = true;
                v.due = now + POINT_TIME * speed;
                self.hint = next.map(|mv| (mv, now));
            }
        } else if !v.pointed {
            self.hint = None;
        }
    }

    // ----- Drawing ---------------------------------------------------------------

    /// The buttons at the bottom while stepping through a game.
    fn viewer_keys(&self, b: &Board) -> Vec<(Key, Area, &'static str)> {
        let Some(v) = &self.viewer else { return Vec::new() };
        let mut keys = vec![
            (Key::Back, "Back", 1.0),
            (Key::Play, if v.playing { "Pause" } else { "Play" }, 1.0),
            (Key::Forward, "Next", 1.0),
        ];
        if !v.best && v.at + 1 < v.line.len() {
            keys.push((Key::Resume, if wide() { "Play on" } else { "Play from here" }, if tall() { 1.7 } else { 2.0 }));
        }
        keys.push((Key::Done, "Done", 1.0));
        let u = b.ui;
        let gap = 6.0 * u;
        if wide() {
            // Down the right side, in place of the game's own buttons.
            let h = ((screen_height() - 6.0 * gap) / 5.0).min(56.0 * u);
            let (x, w, n) = (b.right + gap, screen_width() - b.right - 2.0 * gap, keys.len());
            let y = |i: usize| screen_height() - (n - i) as f32 * (h + gap);
            return keys
                .into_iter()
                .enumerate()
                .map(|(i, (key, label, _))| (key, Area { x, y: y(i), w, h }, label))
                .collect();
        }
        let parts: f32 = keys.iter().map(|k| k.2).sum();
        let gaps = gap * (keys.len() + 1) as f32;
        // Across the bottom of a phone; at the right of a window.
        let (unit, y, h) = if tall() {
            ((screen_width() - gaps) / parts, screen_height() - b.toolbar_h + 7.0 * u, 48.0 * u)
        } else {
            (76.0 * u, screen_height() - 46.0 * u, 36.0 * u)
        };
        let mut x = screen_width() - gaps - unit * parts;
        keys.into_iter()
            .map(|(key, label, part)| {
                x += gap;
                let area = Area { x, y, w: unit * part, h };
                x += area.w;
                (key, area, label)
            })
            .collect()
    }

    fn viewer_caption(&self) -> String {
        let Some(v) = &self.viewer else { return String::new() };
        let (at, count) = (v.at, v.line.len() - 1);
        if v.best {
            return if at == count {
                format!("Best solution: won with {}", flips_text(v.line[at].flips_used()))
            } else {
                format!("Best solution: move {} of {count}", at + 1)
            };
        }
        let slips = self.review.as_ref().and_then(|r| Some(&r.result.as_ref()?.slips));
        let slip = slips.and_then(|slips| slips.iter().find(|s| s.step == at));
        if let Some(slip) = slip {
            let cost = match slip.cost {
                Cost::Win => "lost the win".to_string(),
                Cost::Flips(n) => format!("cost {}", flips_text(n)),
            };
            let better = slip.better.map_or(String::new(), |mv| format!(" Better: {}.", describe(&v.line[at], mv)));
            return format!("Your next move {cost}.{better}");
        }
        if at == count {
            "Your game: where it stands".to_string()
        } else {
            format!("Your game: move {} of {count}", at + 1)
        }
    }

    pub fn draw_viewer(&self, b: &Board, m: Vec2) {
        let theme = b.style.theme;
        let u = b.ui;
        let keys = self.viewer_keys(b);
        let caption = self.viewer_caption();
        if touch() {
            self.draw_pill(b, &caption);
        } else {
            let y = screen_height() - 56.0 * u;
            draw_rectangle(0.0, y, screen_width(), 56.0 * u, theme.header);
            let room = keys.first().map_or(screen_width(), |(_, a, _)| a.x) - 16.0 * u;
            b.text_fit(&caption, &Area { x: 8.0 * u, y, w: room, h: 56.0 * u }, 18.0 * u, TEXT_LIGHT);
        }
        for (key, a, label) in keys {
            let off = match (&self.viewer, key) {
                (Some(v), Key::Back) => v.at == 0,
                (Some(v), Key::Forward) => v.at + 1 == v.line.len(),
                _ => false,
            };
            let colour = if a.contains(m) && !off { theme.button_hover } else { theme.button };
            rounded_rect(a.x, a.y, a.w, a.h, 6.0 * u, colour);
            b.text_fit(label, &a, 16.0 * u, if off { TEXT_SOFT } else { TEXT_LIGHT });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mobe_capsize::game::Deck;

    #[test]
    fn an_attempt_starts_at_the_last_restart() {
        let start = Capsize::new(Deck::Short, 3);
        let step = |g: &Capsize| {
            let mut g = g.clone();
            g.apply(g.legal_moves()[0]).unwrap();
            g
        };
        let (a, b) = (step(&start), step(&step(&start)));
        let history = [start.clone(), a.clone(), b, start.clone()];
        assert_eq!(attempt(&history, &a), [start.clone(), a.clone()]);
        assert_eq!(attempt(&[start.clone(), a.clone()], &start), [start]);
        assert_eq!(attempt(&[], &a), [a], "older saves have no history");
    }

    #[test]
    fn moves_in_words() {
        let mut g = Capsize::lesson();
        let mut words = Vec::new();
        while let Some(mv) = g.lesson_move() {
            words.push(describe(&g, mv));
            g.apply(mv).unwrap();
            g.auto_all();
        }
        assert_eq!(words, ["7♥ onto 6♥", "9♥ to an empty column", "turning over column 2"]);
    }
}
