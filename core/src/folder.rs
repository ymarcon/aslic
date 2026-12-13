//! An association folder: `association.toml` + one folder per fiscal year:
//! `<year>/exercice.json`, with that year's letters (`appels/`, `arretes/`) and exports next to it.
//!
//! Invariants kept here:
//! - years are closed in order and reopened in reverse order, so open years are always the latest ones;
//! - a closed year is never modified;
//! - the opening of a year is always the closing of the previous one (refreshed on every save).

use crate::compta;
use crate::model::*;
use anyhow::{Context, Result, bail};
use chrono::NaiveDate;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub struct Folder {
    pub dir: PathBuf,
    pub assoc: Association,
}

impl Folder {
    pub fn open(dir: impl AsRef<Path>) -> Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        let assoc = Association::load(&dir.join("association.toml"))?;
        let f = Self { dir, assoc };
        f.migrate()?;
        Ok(f)
    }

    /// Earlier layout: `<year>.json`, `courriers/<year>/…`, `exports/compta-<year>.xlsx` → `<year>/…`.
    fn migrate(&self) -> Result<()> {
        let years: Vec<i32> = std::fs::read_dir(&self.dir)?
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.strip_suffix(".json")?.parse().ok())
            .filter(|y| (1900..3000).contains(y))
            .collect();
        for year in years {
            let target = self.path(year);
            if target.exists() {
                bail!("{year}.json et {} existent tous les deux : garder un seul des deux", target.display());
            }
            std::fs::create_dir_all(self.year_dir(year))?;
            std::fs::rename(self.dir.join(format!("{year}.json")), &target)?;
        }
        // generated files: moved when the place is free, old folders removed once empty
        let old = self.dir.join("courriers");
        for e in std::fs::read_dir(&old).into_iter().flatten().flatten() {
            let Some(year) = e.file_name().to_str().and_then(|n| n.parse::<i32>().ok()) else { continue };
            for f in std::fs::read_dir(e.path())?.flatten() {
                let to = self.year_dir(year).join(f.file_name());
                if !to.exists() {
                    std::fs::create_dir_all(self.year_dir(year))?;
                    std::fs::rename(f.path(), to)?;
                }
            }
            let _ = std::fs::remove_dir(e.path());
        }
        let _ = std::fs::remove_dir(&old);
        let exports = self.dir.join("exports");
        for e in std::fs::read_dir(&exports).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let year = name.strip_prefix("compta-").and_then(|n| n.strip_suffix(".xlsx")).and_then(|n| n.parse::<i32>().ok());
            if let Some(year) = year
                && self.year_dir(year).exists()
                && !self.year_dir(year).join(&name).exists()
            {
                std::fs::rename(e.path(), self.year_dir(year).join(&name))?;
            }
        }
        let _ = std::fs::remove_dir(&exports);
        Ok(())
    }

    pub fn years(&self) -> Vec<i32> {
        let mut ys: Vec<i32> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.parse().ok())
            .filter(|&y| self.path(y).exists())
            .collect();
        ys.sort();
        ys
    }

    /// Folder of one year: its accounts, letters and exports.
    pub fn year_dir(&self, year: i32) -> PathBuf {
        self.dir.join(year.to_string())
    }

    fn path(&self, year: i32) -> PathBuf {
        self.year_dir(year).join("exercice.json")
    }

    pub fn year(&self, year: i32) -> Result<Year> {
        self.try_year(year)?.with_context(|| format!("exercice {year} introuvable"))
    }

    pub fn try_year(&self, year: i32) -> Result<Option<Year>> {
        let p = self.path(year);
        if !p.exists() {
            return Ok(None);
        }
        let y = Year::load(&p)?;
        if y.year != year {
            bail!("{} contient l'exercice {}, pas {year}", p.display(), y.year);
        }
        Ok(Some(y))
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
        let todo = y.entries.iter().filter(|e| e.is_unassigned()).count();
        if todo > 0 {
            bail!("{todo} opération(s) bancaire(s) encore « à affecter » en {year}");
        }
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
        let mut next = compta::next_year(&y, &c, y.budget.clone());
        next.letterhead = Some(y.letterhead(&self.assoc)); // same texts to start with
        next.save(&self.path(year + 1))
    }

    /// Association details and letter texts of `year` (open years only).
    pub fn set_letterhead(&self, year: i32, lh: Letterhead) -> Result<()> {
        let errs = lh.validate();
        if !errs.is_empty() {
            bail!("{}", errs.join("\n"));
        }
        let mut y = self.year(year)?;
        y.letterhead = Some(lh);
        self.save(&y)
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

    /// Replace the association rules. Refused when it would change a closed year (its share table)
    /// or remove a member some year still refers to. Open years are recomputed.
    pub fn save_assoc(&mut self, new: Association) -> Result<()> {
        let mut errs = new.validate();
        for year in self.years() {
            let y = self.year(year)?;
            for m in referenced(&y) {
                if new.member(&m).is_none() {
                    errs.push(format!("« {m} » ne peut pas être supprimé : il figure dans l'exercice {year}"));
                }
            }
            if y.closed && self.assoc.share_table(year).ok() != new.share_table(year).ok() {
                errs.push(format!(
                    "la répartition de l'exercice clôturé {year} ne peut pas changer : \
                     créer une nouvelle répartition à partir du premier exercice ouvert"
                ));
            }
        }
        errs.dedup();
        if !errs.is_empty() {
            bail!("{}", errs.join("\n"));
        }
        let path = self.dir.join("association.toml");
        let old = std::mem::replace(&mut self.assoc, new);
        self.assoc.save(&path)?;
        // shares of open years may have changed: refresh the openings that follow them
        let refresh = match self.first_open_year() {
            Some(y) if self.try_year(y)?.is_some() => self.year(y).and_then(|y| self.save(&y)),
            _ => Ok(()),
        };
        if let Err(e) = refresh {
            old.save(&path)?;
            self.assoc = old;
            return Err(e.context("nouvelle répartition inapplicable"));
        }
        Ok(())
    }

    /// Oldest year still open (where a new share table may start); after the last year if all are closed.
    pub fn first_open_year(&self) -> Option<i32> {
        let years = self.years();
        years
            .iter()
            .copied()
            .find(|&y| self.try_year(y).ok().flatten().is_some_and(|y| !y.closed))
            .or(years.last().map(|y| y + 1))
    }

    /// Years using the share table starting in `from_year`, and whether one of them is closed (then it is read-only).
    pub fn table_use(&self, from_year: i32) -> (Vec<i32>, bool) {
        let years: Vec<i32> = self
            .years()
            .into_iter()
            .filter(|&y| self.assoc.share_table(y).is_ok_and(|t| t.from_year == from_year))
            .collect();
        let locked = years.iter().any(|&y| self.try_year(y).ok().flatten().is_some_and(|y| y.closed));
        (years, locked)
    }

    /// Apply a change to an open year; refused (nothing written) if the result is inconsistent.
    pub fn update(&self, year: i32, change: impl FnOnce(&mut Year) -> Result<()>) -> Result<()> {
        let mut y = self.year(year)?;
        if y.closed {
            bail!("l'exercice {year} est clôturé : le rouvrir pour le modifier");
        }
        change(&mut y)?;
        let errs = compta::validate(&self.assoc, &y);
        if !errs.is_empty() {
            bail!("{}", errs.join("\n"));
        }
        self.save(&y)
    }

    /// Add (`at` None), replace or delete (`new` None) a bank line. `at` = (index, line as last read):
    /// refused if the file changed in between.
    pub fn put_entry(&self, year: i32, at: Option<(usize, Entry)>, new: Option<Entry>) -> Result<()> {
        let new = new.map(|mut e| {
            if !e.is_unassigned() {
                e.note = None; // assigned: the import note no longer applies
            }
            e.label = e.label.trim().to_string();
            e
        });
        self.update(year, |y| put(&mut y.entries, at, new))
    }

    /// Add (`id` None), replace or delete (`new` None) a payable of this year.
    pub fn put_payable(&self, year: i32, id: Option<&str>, new: Option<Payable>) -> Result<()> {
        self.update(year, |y| {
            let at = match id {
                Some(id) => Some(
                    y.payables
                        .iter()
                        .position(|p| p.id == id)
                        .with_context(|| format!("dette « {id} » introuvable dans {year} (les dettes reportées ne se modifient pas)"))?,
                ),
                None => None,
            };
            let new = match new {
                Some(mut p) => {
                    p.exercice = year;
                    p.label = p.label.trim().to_string();
                    p.id = match at {
                        Some(i) => y.payables[i].id.clone(), // keep the id: entries may refer to it later
                        None => unique_id(y, &format!("{year}-{}", crate::import::norm(&p.label))),
                    };
                    Some(p)
                }
                None => None,
            };
            match (at, new) {
                (Some(i), Some(p)) => y.payables[i] = p,
                (Some(i), None) => drop(y.payables.remove(i)),
                (None, Some(p)) => y.payables.push(p),
                (None, None) => {}
            }
            Ok(())
        })
    }

    /// Add, replace or delete a transfer between members (same conventions as `put_entry`).
    pub fn put_transfer(&self, year: i32, at: Option<(usize, Transfer)>, new: Option<Transfer>) -> Result<()> {
        self.update(year, |y| put(&mut y.transfers, at, new))
    }
}

/// Add / replace / delete in a list, checking the element is still the one the user saw.
fn put<T: PartialEq>(v: &mut Vec<T>, at: Option<(usize, T)>, new: Option<T>) -> Result<()> {
    match (at, new) {
        (None, Some(n)) => v.push(n),
        (Some((i, old)), n) => {
            if v.get(i) != Some(&old) {
                bail!("la ligne a été modifiée entre-temps : rechargez l'écran");
            }
            match n {
                Some(n) => v[i] = n,
                None => drop(v.remove(i)),
            }
        }
        (None, None) => {}
    }
    Ok(())
}

fn unique_id(y: &Year, base: &str) -> String {
    let taken = |id: &str| y.payables.iter().chain(&y.opening.payables).any(|p| p.id == id);
    let mut id = base.to_string();
    let mut n = 2;
    while taken(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// Members a year file refers to.
fn referenced(y: &Year) -> BTreeSet<MemberId> {
    let mut out: BTreeSet<MemberId> = y.opening.members.keys().cloned().collect();
    out.extend(y.entries.iter().filter_map(|e| e.member.clone()));
    out.extend(y.transfers.iter().flat_map(|t| [t.from.clone(), t.to.clone()]));
    out
}
