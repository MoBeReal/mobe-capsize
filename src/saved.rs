//! The game in progress as text: the position on the table, the start of the deal, and the
//! positions that Undo and Redo go to.

use mobe_capsize::game::{Capsize, Saved};

/// The most positions kept for Undo (and for Redo). Few games come anywhere near.
const MOST_KEPT: usize = 600;

/// Everything needed to carry on with a game later.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedGame {
    pub game: Capsize,
    pub initial: Capsize,
    pub history: Vec<Capsize>,
    pub redo: Vec<Capsize>,
    pub seed: u64,
    pub elapsed: u64,
    pub counted: bool,
    pub recorded: bool,
    pub perfected: bool,
    pub hints: u32,
    pub daily: Option<u32>,
    pub late: bool,
    pub lesson: bool,
}

impl SavedGame {
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for (key, value) in [
            ("seed", self.seed),
            ("elapsed", self.elapsed),
            ("counted", self.counted as u64),
            ("recorded", self.recorded as u64),
            ("perfected", self.perfected as u64),
            ("hints", self.hints as u64),
            ("daily", self.daily.unwrap_or(0) as u64),
            ("late", self.late as u64),
            ("lesson", self.lesson as u64),
        ] {
            out.push_str(&format!("{key}={value}\n"));
        }
        out.push_str(&self.game.save_text());
        out.push_str(&format!("---initial---\n{}", self.initial.save_text()));
        for (name, list) in [("undo", &self.history), ("redo", &self.redo)] {
            for g in &list[list.len().saturating_sub(MOST_KEPT)..] {
                out.push_str(&format!("---{name}---\n{}", g.save_text()));
            }
        }
        out
    }

    /// Read a saved game. Games saved before version 0.5 have no positions for Undo.
    pub fn from_text(text: &str) -> Option<SavedGame> {
        // Every part after the first starts with its name.
        let mut parts = text.split("\n---");
        let current = parts.next()?;
        let head = Saved::parse(current)?;
        let game = Capsize::load_text(current)?;
        let load = |body: &str| Capsize::load_text(body).filter(|g| g.deck() == game.deck());
        let mut initial = None;
        let (mut history, mut redo) = (Some(Vec::new()), Some(Vec::new()));
        for part in parts {
            let Some((name, body)) = part.split_once("---") else { continue };
            // One damaged position makes that whole list useless.
            let add = |list: &mut Option<Vec<Capsize>>| match (list.as_mut(), load(body)) {
                (Some(l), Some(g)) => l.push(g),
                _ => *list = None,
            };
            match name {
                "initial" => initial = load(body),
                "undo" => add(&mut history),
                "redo" => add(&mut redo),
                _ => {}
            }
        }
        let on = |key: &str| head.num::<u8>(key) == Some(1);
        Some(SavedGame {
            initial: initial.unwrap_or_else(|| game.clone()),
            game,
            history: history.unwrap_or_default(),
            redo: redo.unwrap_or_default(),
            seed: head.num("seed").unwrap_or(0),
            elapsed: head.num("elapsed").unwrap_or(0),
            counted: on("counted"),
            recorded: on("recorded"),
            perfected: on("perfected"),
            hints: head.num("hints").unwrap_or(0),
            daily: head.num::<u32>("daily").filter(|d| *d > 0),
            late: on("late"),
            lesson: on("lesson"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mobe_capsize::game::Deck;

    fn played() -> SavedGame {
        let initial = Capsize::new(Deck::Full, 77);
        let mut line = vec![initial.clone()];
        for i in 0..9 {
            let mut g = line[i].clone();
            let moves = g.legal_moves();
            g.apply(moves[i % moves.len()]).unwrap();
            line.push(g);
        }
        let redo = vec![line.pop().unwrap(), line.pop().unwrap()];
        SavedGame {
            game: line.pop().unwrap(),
            initial,
            history: line,
            redo,
            seed: 77,
            elapsed: 63,
            counted: true,
            recorded: true,
            perfected: false,
            hints: 2,
            daily: Some(20261225),
            late: true,
            lesson: false,
        }
    }

    #[test]
    fn everything_comes_back() {
        let saved = played();
        assert_eq!(SavedGame::from_text(&saved.to_text()), Some(saved));
    }

    #[test]
    fn games_from_older_versions_still_load() {
        let saved = played();
        let text = format!(
            "seed=77\nelapsed=63\ncounted=1\ndaily=0\n{}---initial---\n{}",
            saved.game.save_text(),
            saved.initial.save_text()
        );
        let old = SavedGame::from_text(&text).unwrap();
        assert_eq!((&old.game, &old.initial), (&saved.game, &saved.initial));
        assert!(old.history.is_empty() && old.counted && !old.recorded && old.daily.is_none());
    }

    #[test]
    fn a_damaged_history_is_left_out() {
        let text = played().to_text();
        let cut = &text[..text.len() - 40]; // the file ends in the middle of a position
        let saved = SavedGame::from_text(cut).unwrap();
        assert_eq!(saved.history, played().history);
        assert!(saved.redo.is_empty());
    }
}
