//! Undo the last actions, across the whole folder.
//!
//! Before an action, the rules and accounts of every year (`<year>/association.toml`,
//! `<year>/exercice.json`) are copied to `.historique/<n>/`, with what the action was. Undoing puts
//! the latest copy back, so it also undoes what an action changed in other years (openings of the
//! following years, a year created). An action that changed nothing leaves no copy.
//! Generated files (letters, previews, workbooks) are not covered: they are made again on demand.

use crate::folder::Folder;
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Copies kept: older ones are dropped.
const KEEP: usize = 100;
const FILES: [&str; 2] = ["association.toml", "exercice.json"];

type State = BTreeMap<PathBuf, Vec<u8>>;

impl Folder {
    fn history_dir(&self) -> PathBuf {
        self.dir.join(".historique")
    }

    /// Rules and accounts of every year, by path relative to the folder.
    fn state(&self) -> Result<State> {
        let mut out = State::new();
        for d in std::fs::read_dir(&self.dir)?.flatten() {
            let Some(year) = d.file_name().to_str().filter(|n| n.parse::<i32>().is_ok()).map(String::from) else { continue };
            for f in FILES {
                let rel = PathBuf::from(&year).join(f);
                if let Ok(bytes) = std::fs::read(self.dir.join(&rel)) {
                    out.insert(rel, bytes);
                }
            }
        }
        Ok(out)
    }

    /// Steps kept, oldest first.
    fn steps(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(self.history_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|d| d.file_name().to_str().is_some_and(|n| n.parse::<u64>().is_ok()))
            .map(|d| d.path())
            .collect();
        v.sort();
        v
    }

    /// Runs `action` (described by `what`, shown when undoing it) and keeps what was there before.
    pub fn record<T>(&self, what: &str, action: impl FnOnce(&Self) -> Result<T>) -> Result<T> {
        let before = self.state()?;
        let out = action(self);
        if self.state()? != before {
            let next = self.steps().last().and_then(|p| p.file_name()?.to_str()?.parse::<u64>().ok()).map_or(1, |n| n + 1);
            let step = self.history_dir().join(format!("{next:06}"));
            for (rel, bytes) in &before {
                let p = step.join(rel);
                std::fs::create_dir_all(p.parent().unwrap())?;
                std::fs::write(&p, bytes)?;
            }
            std::fs::create_dir_all(&step)?;
            std::fs::write(step.join("action.txt"), what)?;
            let steps = self.steps();
            for old in &steps[..steps.len().saturating_sub(KEEP)] {
                std::fs::remove_dir_all(old)?;
            }
        }
        out
    }

    /// What undo would take back, if anything.
    pub fn last_action(&self) -> Option<String> {
        std::fs::read_to_string(self.steps().last()?.join("action.txt")).ok()
    }

    /// Takes back the last action; returns what it was (None: nothing to undo).
    pub fn undo(&self) -> Result<Option<String>> {
        let Some(step) = self.steps().pop() else { return Ok(None) };
        let what = std::fs::read_to_string(step.join("action.txt")).unwrap_or_default();
        let mut saved = State::new();
        for d in std::fs::read_dir(&step)?.flatten().filter(|d| d.path().is_dir()) {
            for f in FILES {
                let rel = PathBuf::from(d.file_name()).join(f);
                if let Ok(bytes) = std::fs::read(step.join(&rel)) {
                    saved.insert(rel, bytes);
                }
            }
        }
        // files the action created go away (a prepared year: its folder too, if nothing else is in it)
        for rel in self.state()?.keys().filter(|r| !saved.contains_key(*r)) {
            std::fs::remove_file(self.dir.join(rel))?;
            let _ = std::fs::remove_dir(self.dir.join(rel.parent().unwrap()));
        }
        for (rel, bytes) in &saved {
            std::fs::create_dir_all(self.dir.join(rel.parent().unwrap()))?;
            std::fs::write(self.dir.join(rel), bytes).with_context(|| format!("{}", rel.display()))?;
        }
        std::fs::remove_dir_all(&step)?;
        Ok(Some(what))
    }
}
