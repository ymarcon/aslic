//! An association folder: one folder per fiscal year, each self-contained:
//! `<year>/association.toml` (members, share table, budget lines, texts: the rules of that year),
//! `<year>/exercice.json` (the accounts), its bank statements (`releves/`), its supporting documents (`justificatifs/`, linked to bank
//! lines), and the year's letters (`appels/`, `arretes/`) and exports.
//!
//! Invariants kept here:
//! - years are closed in order and reopened in reverse order, so open years are always the latest ones;
//! - a closed year is never modified, neither its accounts nor its rules;
//! - a new year starts with a copy of the previous year's rules;
//! - the opening of a year is always the closing of the previous one (refreshed on every save).

use crate::compta;
use crate::model::*;
use anyhow::{Context, Result, bail};
use chrono::NaiveDate;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub struct Folder {
    pub dir: PathBuf,
}

impl Folder {
    pub fn open(dir: impl AsRef<Path>) -> Result<Self> {
        let f = Self { dir: dir.as_ref().to_path_buf() };
        f.migrate()?;
        if f.years().is_empty() {
            bail!("{} : aucun exercice (dossier <année>/ avec association.toml et exercice.json)", f.dir.display());
        }
        Ok(f)
    }

    /// Earlier layouts: `<year>.json`, `courriers/<year>/…`, `exports/compta-<year>.xlsx` → `<year>/…`;
    /// one `association.toml` for all years → one per year (kept as `association.toml.ancien`).
    fn migrate(&self) -> Result<()> {
        let years: Vec<i32> = std::fs::read_dir(&self.dir)
            .with_context(|| self.dir.display().to_string())?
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

        // rules: split the common file into the years (computed first, then written)
        let common = self.dir.join("association.toml");
        if !common.exists() {
            return Ok(());
        }
        let legacy: Legacy = {
            let s = std::fs::read_to_string(&common)?;
            toml::from_str(&s).with_context(|| common.display().to_string())?
        };
        let mut todo = vec![];
        for year in self.years_with_accounts() {
            if self.assoc_path(year).exists() {
                continue;
            }
            // a year's own letterhead (previous version) wins over the common texts
            let mut raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(self.path(year))?)?;
            let lh = match raw.as_object_mut().and_then(|o| o.remove("letterhead")) {
                Some(v) if !v.is_null() => Some(serde_json::from_value::<Letterhead>(v)?),
                _ => None,
            };
            todo.push((year, legacy.for_year(year, lh)?, raw));
        }
        for (year, assoc, raw) in todo {
            assoc.save(&self.assoc_path(year))?;
            std::fs::write(self.path(year), serde_json::to_string_pretty(&raw)? + "\n")?;
        }
        std::fs::rename(&common, self.dir.join("association.toml.ancien"))?;
        Ok(())
    }

    fn years_with_accounts(&self) -> Vec<i32> {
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

    /// Years with their accounts and their rules.
    pub fn years(&self) -> Vec<i32> {
        self.years_with_accounts().into_iter().filter(|&y| self.assoc_path(y).exists()).collect()
    }

    /// Folder of one year: its rules, accounts, letters and exports.
    pub fn year_dir(&self, year: i32) -> PathBuf {
        self.dir.join(year.to_string())
    }

    fn path(&self, year: i32) -> PathBuf {
        self.year_dir(year).join("exercice.json")
    }

    fn assoc_path(&self, year: i32) -> PathBuf {
        self.year_dir(year).join("association.toml")
    }

    /// Rules of `year`.
    pub fn assoc(&self, year: i32) -> Result<Association> {
        Association::load(&self.assoc_path(year))
    }

    /// Name of the association as of the latest year.
    pub fn name(&self) -> Result<String> {
        let last = *self.years().last().context("aucun exercice")?;
        Ok(self.assoc(last)?.name)
    }

    /// Winter temperatures (`hivers.toml`), if the folder has them.
    pub fn winters(&self) -> Result<Option<Winters>> {
        let p = self.dir.join("hivers.toml");
        if !p.exists() {
            return Ok(None);
        }
        let s = std::fs::read_to_string(&p).with_context(|| p.display().to_string())?;
        Ok(Some(toml::from_str(&s).with_context(|| p.display().to_string())?))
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
    /// A member carried with a balance into a year whose rules do not know them yet is added to
    /// those rules (without a share): they must get their statement.
    pub fn save(&self, y: &Year) -> Result<()> {
        if self.try_year(y.year)?.is_some_and(|old| old.closed) {
            bail!("l'exercice {} est clôturé : le rouvrir pour le modifier", y.year);
        }
        // compute everything before writing anything
        let mut chain = vec![y.clone()];
        let mut rules = vec![];
        let mut prev_assoc = self.assoc(y.year)?;
        while let Some(mut next) = self.try_year(chain.last().unwrap().year + 1)? {
            let prev = chain.last().unwrap();
            let c = compta::close(&prev_assoc, prev).with_context(|| format!("report vers {} impossible", next.year))?;
            next.opening = compta::opening_of(&c);
            let mut a = self.assoc(next.year)?;
            let missing: Vec<Member> = next
                .opening
                .members
                .keys()
                .filter(|m| a.member(m).is_none())
                .filter_map(|m| prev_assoc.member(m).cloned())
                .collect();
            if !missing.is_empty() {
                a.members.extend(missing);
                rules.push((next.year, a.clone()));
            }
            prev_assoc = a;
            chain.push(next);
        }
        for (year, a) in &rules {
            a.save(&self.assoc_path(*year))?;
        }
        for y in &chain {
            y.save(&self.path(y.year))?;
        }
        Ok(())
    }

    /// Close `year`: checks the accounts, locks the year (accounts and rules). Creates the next year
    /// (same budget and rules to start with) if it does not exist yet.
    pub fn close_year(&self, year: i32) -> Result<()> {
        let mut y = self.year(year)?;
        if y.closed {
            bail!("l'exercice {year} est déjà clôturé");
        }
        if self.try_year(year - 1)?.is_some_and(|p| !p.closed) {
            bail!("clôturer d'abord l'exercice {}", year - 1);
        }
        compta::close(&self.assoc(year)?, &y)?; // refuses inconsistent accounts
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

    /// Create year+1 (to prepare its budget): copy of the rules, opening = current closing of `year`.
    pub fn create_next(&self, year: i32) -> Result<()> {
        if self.try_year(year + 1)?.is_some() {
            bail!("l'exercice {} existe déjà", year + 1);
        }
        let (a, y) = (self.assoc(year)?, self.year(year)?);
        let c = compta::close(&a, &y)?;
        let next = compta::next_year(&y, &c, y.budget.clone());
        a.save(&self.assoc_path(year + 1))?;
        next.save(&self.path(year + 1))
    }

    /// Budget (draft or voted) and date of the general assembly that voted it.
    pub fn set_budget(&self, year: i32, budget: BTreeMap<CategoryId, Money>, ag_date: Option<NaiveDate>) -> Result<()> {
        let (a, mut y) = (self.assoc(year)?, self.year(year)?);
        for c in budget.keys() {
            if a.category(c).is_none() {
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

    /// Replace the rules of an open year. Refused when the year's accounts would no longer hold
    /// (a member or budget line they use removed…). Following years are recomputed.
    pub fn save_assoc(&self, year: i32, new: Association) -> Result<()> {
        let y = self.year(year)?;
        if y.closed {
            bail!("l'exercice {year} est clôturé : ses règles ne changent plus (le rouvrir pour les modifier)");
        }
        let mut errs = new.validate();
        for m in referenced(&y) {
            if new.member(&m).is_none() {
                errs.push(format!("« {m} » ne peut pas être supprimé : il figure dans les comptes {year}"));
            }
        }
        if errs.is_empty() {
            errs = compta::validate(&new, &y);
        }
        if !errs.is_empty() {
            bail!("{}", errs.join("\n"));
        }
        let path = self.assoc_path(year);
        let old = self.assoc(year)?;
        new.save(&path)?;
        // shares may have changed: refresh the openings that follow
        if let Err(e) = self.save(&y) {
            old.save(&path)?;
            return Err(e.context("nouvelles règles inapplicables"));
        }
        Ok(())
    }

    /// Years before `year`, for suggestions from past lines.
    pub fn history(&self, year: i32) -> Result<Vec<Year>> {
        self.years().into_iter().filter(|&y| y < year).map(|y| self.year(y)).collect()
    }

    /// Where the opening of `year` is not the closing of the previous year (normally impossible:
    /// years imported from earlier records may disagree). Empty when they agree or there is no previous year.
    pub fn carry_differences(&self, year: i32) -> Result<Vec<String>> {
        let (Some(prev), Some(y)) = (self.try_year(year - 1)?, self.try_year(year)?) else { return Ok(vec![]) };
        let expected = compta::opening_of(&compta::close(&self.assoc(year - 1)?, &prev)?);
        let (got, eur) = (&y.opening, crate::letters::eur);
        let mut out = vec![];
        if got.bank != expected.bank {
            out.push(format!("banque : {} au lieu de {} (écart {})", eur(got.bank), eur(expected.bank), eur(got.bank - expected.bank)));
        }
        let ids: BTreeSet<&MemberId> = got.members.keys().chain(expected.members.keys()).collect();
        for m in ids {
            let (g, e) = (got.members.get(m).copied().unwrap_or_default(), expected.members.get(m).copied().unwrap_or_default());
            if g != e {
                out.push(format!("solde de « {m} » : {} au lieu de {}", eur(g), eur(e)));
            }
        }
        for p in &got.payables {
            match expected.payables.iter().find(|q| q.id == p.id) {
                None => out.push(format!("dette « {} » ({}) absente de la clôture {}", p.label, eur(p.amount), year - 1)),
                Some(q) if q != p => out.push(format!("dette « {} » : {} au lieu de {}", p.label, eur(p.amount), eur(q.amount))),
                _ => {}
            }
        }
        for q in expected.payables.iter().filter(|q| !got.payables.iter().any(|p| p.id == q.id)) {
            out.push(format!("dette « {} » ({}) de la clôture {} non reprise", q.label, eur(q.amount), year - 1));
        }
        Ok(out)
    }

    /// Apply a change to an open year; refused (nothing written) if the result is inconsistent.
    pub fn update(&self, year: i32, change: impl FnOnce(&mut Year) -> Result<()>) -> Result<()> {
        let mut y = self.year(year)?;
        if y.closed {
            bail!("l'exercice {year} est clôturé : le rouvrir pour le modifier");
        }
        change(&mut y)?;
        let errs = compta::validate(&self.assoc(year)?, &y);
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
        if let Some(e) = &new {
            for d in &e.documents {
                self.document(year, JUSTIFICATIFS, d)?;
            }
        }
        self.update(year, |y| put(&mut y.entries, at, new))
    }

    /// Folder of the year's files of one kind: `JUSTIFICATIFS` (invoices, receipts) or `RELEVES`
    /// (bank statements); any other name is refused.
    pub fn documents_dir(&self, year: i32, kind: &str) -> Result<PathBuf> {
        if ![JUSTIFICATIFS, RELEVES].contains(&kind) {
            bail!("dossier de documents inconnu : « {kind} »");
        }
        Ok(self.year_dir(year).join(kind))
    }

    /// File names of the year's documents of one kind, sorted.
    pub fn documents(&self, year: i32, kind: &str) -> Vec<String> {
        let Ok(dir) = self.documents_dir(year, kind) else { return vec![] };
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|d| d.path().is_file())
            .filter_map(|d| d.file_name().into_string().ok())
            .filter(|n| !n.starts_with('.'))
            .collect();
        v.sort_by_key(|n| n.to_lowercase());
        v
    }

    /// Path of one document; refused for a name that is not a plain file name of the folder.
    pub fn document(&self, year: i32, kind: &str, name: &str) -> Result<PathBuf> {
        let dir = self.documents_dir(year, kind)?;
        let p = dir.join(name);
        if name.starts_with('.') || Path::new(name).file_name().and_then(|n| n.to_str()) != Some(name) || !p.is_file() {
            bail!("fichier « {name} » introuvable dans {}", dir.display());
        }
        Ok(p)
    }

    /// Copies PDFs or images into the year's documents; returns their names there (renamed
    /// « facture (2).pdf » when the name is taken). Not undoable: files are not in `.historique/`.
    pub fn add_documents(&self, year: i32, kind: &str, files: &[PathBuf]) -> Result<Vec<String>> {
        let dir = self.documents_dir(year, kind)?;
        if self.year(year)?.closed {
            bail!("l'exercice {year} est clôturé : le rouvrir pour ajouter des documents");
        }
        for f in files {
            let ext = f.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if !DOCUMENT_TYPES.contains(&ext.as_str()) {
                bail!("{} : type de fichier non accepté (possibles : {})", f.display(), DOCUMENT_TYPES.join(", "));
            }
        }
        std::fs::create_dir_all(&dir)?;
        let mut out = vec![];
        for f in files {
            let (stem, ext) = (f.file_stem().and_then(|s| s.to_str()).unwrap_or("document"), f.extension().and_then(|e| e.to_str()).unwrap_or(""));
            let mut name = format!("{stem}.{ext}");
            let mut n = 2;
            while dir.join(&name).exists() {
                name = format!("{stem} ({n}).{ext}");
                n += 1;
            }
            std::fs::copy(f, dir.join(&name)).with_context(|| f.display().to_string())?;
            out.push(name);
        }
        Ok(out)
    }

    /// Deletes a document that no line refers to (unlink it first).
    pub fn delete_document(&self, year: i32, kind: &str, name: &str) -> Result<()> {
        let y = self.year(year)?;
        if y.closed {
            bail!("l'exercice {year} est clôturé : le rouvrir pour supprimer un document");
        }
        let p = self.document(year, kind, name)?;
        if let Some(e) = y.entries.iter().find(|e| kind == JUSTIFICATIFS && e.documents.iter().any(|d| d == name)) {
            bail!("« {name} » est rattaché à l'opération « {} » du {} : le détacher d'abord", e.label, e.date.format("%d/%m/%Y"));
        }
        Ok(std::fs::remove_file(p)?)
    }

    /// Links a document to a bank line (`to` = index, line as last read), or to none; it leaves the
    /// line it was on.
    pub fn link_document(&self, year: i32, name: &str, to: Option<(usize, Entry)>) -> Result<()> {
        self.document(year, JUSTIFICATIFS, name)?;
        self.update(year, |y| {
            if let Some((i, old)) = &to
                && y.entries.get(*i) != Some(old)
            {
                bail!("la ligne a été modifiée entre-temps : rechargez l'écran");
            }
            for e in &mut y.entries {
                e.documents.retain(|d| d != name);
            }
            if let Some((i, _)) = to {
                y.entries[i].documents.push(name.to_string());
            }
            Ok(())
        })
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

/// Sub-folders of a year holding documents: supporting documents (linked to bank lines) and bank statements.
pub const JUSTIFICATIFS: &str = "justificatifs";
pub const RELEVES: &str = "releves";

/// Extensions accepted as documents.
pub const DOCUMENT_TYPES: [&str; 6] = ["pdf", "png", "jpg", "jpeg", "webp", "gif"];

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
