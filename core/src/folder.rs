//! An association folder: `association.toml` + one `<year>.json` per fiscal year.
//!
//! Invariants kept here:
//! - years are closed in order and reopened in reverse order, so open years are always the latest ones;
//! - a closed year is never modified;
//! - the opening of a year is always the closing of the previous one (refreshed on every save).

use crate::compta;
use crate::model::*;
use anyhow::{Context, Result, bail};
use chrono::NaiveDate;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub struct Folder {
    pub dir: PathBuf,
    pub assoc: Association,
}

impl Folder {
    pub fn open(dir: impl AsRef<Path>) -> Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        let assoc = Association::load(&dir.join("association.toml"))?;
        Ok(Self { dir, assoc })
    }

    pub fn years(&self) -> Vec<i32> {
        let mut ys: Vec<i32> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.strip_suffix(".json")?.parse().ok())
            .collect();
        ys.sort();
        ys
    }

    fn path(&self, year: i32) -> PathBuf {
        self.dir.join(format!("{year}.json"))
    }

    pub fn year(&self, year: i32) -> Result<Year> {
        self.try_year(year)?.with_context(|| format!("exercice {year} introuvable"))
    }

    pub fn try_year(&self, year: i32) -> Result<Option<Year>> {
        let p = self.path(year);
        if p.exists() { Year::load(&p).map(Some) } else { Ok(None) }
    }

    /// Save an open year, then carry its closing into the following years' openings.
    pub fn save(&self, y: &Year) -> Result<()> {
        if self.try_year(y.year)?.is_some_and(|old| old.closed) {
            bail!("l'exercice {} est clôturé : le rouvrir pour le modifier", y.year);
        }
        // compute everything before writing anything
        let mut chain = vec![y.clone()];
        while let Some(mut next) = self.try_year(chain.last().unwrap().year + 1)? {
            let prev = chain.last().unwrap();
            let c = compta::close(&self.assoc, prev)
                .with_context(|| format!("report vers {} impossible", next.year))?;
            next.opening = compta::opening_of(&c);
            chain.push(next);
        }
        for y in &chain {
            y.save(&self.path(y.year))?;
        }
        Ok(())
    }

    /// Close `year`: checks the accounts, locks the year. Creates the next year (same budget to start
    /// with) if it does not exist yet.
    pub fn close_year(&self, year: i32) -> Result<()> {
        let mut y = self.year(year)?;
        if y.closed {
            bail!("l'exercice {year} est déjà clôturé");
        }
        if self.try_year(year - 1)?.is_some_and(|p| !p.closed) {
            bail!("clôturer d'abord l'exercice {}", year - 1);
        }
        compta::close(&self.assoc, &y)?; // refuses inconsistent accounts
        self.save(&y)?; // refreshes the next year's opening
        y.closed = true;
        y.save(&self.path(year))?;
        if self.try_year(year + 1)?.is_none() {
            self.create_next(year)?;
        }
        Ok(())
    }

    pub fn reopen_year(&self, year: i32) -> Result<()> {
        let mut y = self.year(year)?;
        if self.try_year(year + 1)?.is_some_and(|n| n.closed) {
            bail!("rouvrir d'abord l'exercice {}", year + 1);
        }
        y.closed = false;
        y.save(&self.path(year))
    }

    /// Create year+1 (to prepare its budget), opening = current closing of `year`.
    pub fn create_next(&self, year: i32) -> Result<()> {
        if self.try_year(year + 1)?.is_some() {
            bail!("l'exercice {} existe déjà", year + 1);
        }
        let y = self.year(year)?;
        let c = compta::close(&self.assoc, &y)?;
        compta::next_year(&y, &c, y.budget.clone()).save(&self.path(year + 1))
    }

    /// Budget (draft or voted) and date of the general assembly that voted it.
    pub fn set_budget(&self, year: i32, budget: BTreeMap<CategoryId, Money>, ag_date: Option<NaiveDate>) -> Result<()> {
        let mut y = self.year(year)?;
        for c in budget.keys() {
            if self.assoc.category(c).is_none() {
                bail!("catégorie inconnue « {c} »");
            }
        }
        if budget.values().any(|v| v.is_sign_negative()) {
            bail!("un montant de budget ne peut pas être négatif");
        }
        y.budget = budget.into_iter().filter(|(_, v)| !v.is_zero()).collect();
        y.ag_date = ag_date;
        self.save(&y)
    }

    /// A statement of `year` is provisional until the general assembly that approves it, i.e. the one
    /// recorded on the following year, has taken place.
    pub fn provisional(&self, year: i32) -> Result<bool> {
        Ok(self.try_year(year + 1)?.is_none_or(|n| n.ag_date.is_none()))
    }
}
