//! Data stored on disk, one folder per fiscal year: `association.toml` (who, shares, texts: the rules
//! of that year) and `exercice.json` (the accounts). A closed year keeps both, unchanged.

use anyhow::{Context, Result, bail};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub type MemberId = String;
pub type CategoryId = String;
pub type Money = Decimal;

/// The rules of one fiscal year.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Association {
    pub name: String,
    pub address: String,
    /// Used in letters: "<city>, le 13/12/2026".
    pub city: String,
    pub members: Vec<Member>,
    pub categories: Vec<Category>,
    pub letters: Letters,
    /// Share table (répartition) of the year.
    pub shares: ShareTable,
}

/// Earlier format: one `association.toml` for all years, share tables with a starting year.
/// Only read, to split it into the year folders.
#[derive(Debug, Clone, Deserialize)]
pub struct Legacy {
    pub name: String,
    pub address: String,
    pub city: String,
    pub share_tables: Vec<LegacyShareTable>,
    pub members: Vec<Member>,
    pub categories: Vec<Category>,
    pub letters: Letters,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LegacyShareTable {
    pub from_year: i32,
    #[serde(flatten)]
    pub table: ShareTable,
}

impl Legacy {
    /// Rules of `year`: the table in force, and the year's own letterhead if it had one.
    pub fn for_year(&self, year: i32, letterhead: Option<Letterhead>) -> Result<Association> {
        let t = self
            .share_tables
            .iter()
            .filter(|t| t.from_year <= year)
            .max_by_key(|t| t.from_year)
            .with_context(|| format!("aucune répartition applicable à l'exercice {year}"))?;
        let mut a = Association {
            name: self.name.clone(),
            address: self.address.clone(),
            city: self.city.clone(),
            members: self.members.clone(),
            categories: self.categories.clone(),
            letters: self.letters.clone(),
            shares: t.table.clone(),
        };
        if let Some(lh) = letterhead {
            a.set_letterhead(lh);
        }
        Ok(a)
    }
}

/// Texts of the letters. Placeholders: {annee}, {annee_precedente}, {date_ag}.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Letters {
    /// Body of the call for payment.
    pub call: String,
    /// Alternative bodies, chosen by `Member::letter`.
    #[serde(default)]
    pub variants: BTreeMap<String, String>,
    /// How to pay (cheque payee, bank, IBAN, BIC), printed under the amount due.
    pub payment: String,
    pub signature: String,
}

/// A stretch of road the shares are computed from.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Segment {
    pub id: String,
    pub label: String,
    pub length_m: Decimal,
}

/// Share table (répartition) of a year.
/// The owner of a lot on 1 January is charged for the whole year: a sale during the year
/// only shows in the next year's table.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ShareTable {
    /// Road segments and their lengths.
    pub segments: Vec<Segment>,
    pub lots: Vec<Lot>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Lot {
    pub member: MemberId,
    #[serde(default)]
    pub parcels: Vec<String>,
    pub dwellings: u32,
    /// Segments this lot uses.
    pub segments: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Member {
    pub id: MemberId,
    pub name: String,
    pub address: String,
    /// Letter variant for calls (e.g. "copro"); default text when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letter: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Category {
    pub id: CategoryId,
    pub label: String,
    /// Line of the result / budget the category rolls up into.
    pub group: String,
}

/// What a year's letters are signed and headed with: association details and letter texts
/// (the part of the year's rules edited in the Courriers tab).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Letterhead {
    pub name: String,
    pub address: String,
    pub city: String,
    pub letters: Letters,
}

pub const PLACEHOLDERS: [&str; 3] = ["{annee}", "{annee_precedente}", "{date_ag}"];

impl Letterhead {
    pub fn validate(&self) -> Vec<String> {
        let mut errs = vec![];
        let l = &self.letters;
        for (what, v) in [
            ("nom de l'association", &self.name),
            ("ville", &self.city),
            ("texte de l'appel", &l.call),
            ("modalités de paiement", &l.payment),
            ("signature", &l.signature),
        ] {
            if v.trim().is_empty() {
                errs.push(format!("{what} : à renseigner"));
            }
        }
        let texts = [("texte de l'appel", &l.call), ("modalités de paiement", &l.payment), ("signature", &l.signature)];
        for (what, t) in texts.into_iter().chain(l.variants.iter().map(|(k, v)| (k.as_str(), v))) {
            let mut rest = t.as_str();
            while let Some(i) = rest.find('{') {
                let end = rest[i..].find('}').map(|j| i + j + 1).unwrap_or(rest.len());
                if !PLACEHOLDERS.contains(&&rest[i..end]) {
                    errs.push(format!("{what} : « {} » inconnu (possibles : {})", &rest[i..end], PLACEHOLDERS.join(", ")));
                }
                rest = &rest[end..];
            }
        }
        errs
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Year {
    pub year: i32,
    #[serde(default)]
    pub closed: bool,
    /// Date of the general assembly that voted this year's budget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ag_date: Option<NaiveDate>,
    pub opening: Opening,
    /// Budget voted by the general assembly, per category.
    #[serde(default)]
    pub budget: BTreeMap<CategoryId, Money>,
    /// Bank movements, in any order.
    #[serde(default)]
    pub entries: Vec<Entry>,
    /// Expenses of this fiscal year not paid at closing (invoice not received, snow estimate…).
    #[serde(default)]
    pub payables: Vec<Payable>,
    /// Amounts moved from one member's account to another's, outside the bank
    /// (e.g. seller's credit passed to the buyer at a sale).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transfers: Vec<Transfer>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Transfer {
    pub date: NaiveDate,
    pub label: String,
    pub from: MemberId,
    pub to: MemberId,
    pub amount: Money,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Opening {
    pub bank: Money,
    /// Member balance: positive = credit (member paid ahead), negative = owes.
    pub members: BTreeMap<MemberId, Money>,
    /// Payables of previous years still open.
    #[serde(default)]
    pub payables: Vec<Payable>,
}

/// One bank movement. At most one of `member`, `category`, `settles` is set; none = "à affecter"
/// (counted in the bank, nowhere else; the year cannot be closed until it is assigned).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub date: NaiveDate,
    pub label: String,
    /// Positive = money in, negative = money out.
    pub amount: Money,
    /// Contribution paid by a member.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub member: Option<MemberId>,
    /// Expense of this fiscal year.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<CategoryId>,
    /// Payment of payables from previous years (their ids): usually one; several when one payment
    /// covers them together (e.g. three winters of snow removal paid at once). Written as a single
    /// id when there is one.
    #[serde(default, skip_serializing_if = "Vec::is_empty", with = "one_or_many")]
    pub settles: Vec<String>,
    /// Why an imported line could not be assigned (shown until it is).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Supporting documents (invoice, receipt): file names in `<year>/justificatifs/`.
    /// A document belongs to one line at most.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub documents: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Payable {
    pub id: String,
    pub label: String,
    pub category: CategoryId,
    pub exercice: i32,
    pub amount: Money,
}

pub enum EntryKind<'a> {
    Payment(&'a str),
    Expense(&'a str),
    Settlement(&'a [String]),
    Unassigned,
}

impl Entry {
    pub fn is_unassigned(&self) -> bool {
        self.member.is_none() && self.category.is_none() && self.settles.is_empty()
    }

    pub fn kind(&self) -> Result<EntryKind<'_>> {
        match (&self.member, &self.category, self.settles.as_slice()) {
            (Some(m), None, []) => Ok(EntryKind::Payment(m)),
            (None, Some(c), []) => Ok(EntryKind::Expense(c)),
            (None, None, []) => Ok(EntryKind::Unassigned),
            (None, None, p) => Ok(EntryKind::Settlement(p)),
            _ => bail!(
                "{} « {} » : un seul choix parmi propriétaire, poste de dépense ou dette réglée",
                self.date.format("%d/%m/%Y"),
                self.label
            ),
        }
    }
}

/// `hivers.toml`, at the root of the association folder (optional, edited by hand): mean temperature
/// of the winter that starts in each fiscal year, drawn on the chart of the snow-removal `group`.
/// Not in the year folders: a closed year is read-only, and a new year copies the previous rules.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Winters {
    pub group: String,
    /// Fiscal year → °C (TOML keys are strings: `2025 = 0.8`).
    pub temperatures: BTreeMap<String, f64>,
}

impl Association {
    pub fn load(path: &Path) -> Result<Self> {
        let s = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
        toml::from_str(&s).with_context(|| path.display().to_string())
    }

    pub fn letterhead(&self) -> Letterhead {
        Letterhead { name: self.name.clone(), address: self.address.clone(), city: self.city.clone(), letters: self.letters.clone() }
    }

    pub fn set_letterhead(&mut self, lh: Letterhead) {
        (self.name, self.address, self.city, self.letters) = (lh.name, lh.address, lh.city, lh.letters);
    }

    /// Atomic write, like `Year::save`.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension("toml.tmp");
        std::fs::write(&tmp, toml::to_string_pretty(self)?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Consistency of the rules themselves (not of the years using them).
    pub fn validate(&self) -> Vec<String> {
        let mut errs = vec![];
        let mut ids = std::collections::HashSet::new();
        for m in &self.members {
            if m.id.trim().is_empty() || m.id != m.id.trim() {
                errs.push(format!("identifiant de propriétaire vide ou entouré d'espaces « {} »", m.id));
            }
            if !ids.insert(&m.id) {
                errs.push(format!("identifiant « {} » en double", m.id));
            }
            if m.name.trim().is_empty() {
                errs.push(format!("« {} » : nom manquant", m.id));
            }
            if let Some(v) = &m.letter
                && !self.letters.variants.contains_key(v)
            {
                errs.push(format!("« {} » : modèle de courrier « {v} » inconnu", m.id));
            }
        }
        errs.extend(self.letterhead().validate());
        {
            let t = &self.shares;
            let at = "répartition";
            let mut segs = std::collections::HashSet::new();
            for s in &t.segments {
                if s.id.trim().is_empty() || !segs.insert(&s.id) {
                    errs.push(format!("{at} : tronçon « {} » vide ou en double", s.id));
                }
                if s.length_m <= rust_decimal::Decimal::ZERO {
                    errs.push(format!("{at} : longueur du tronçon « {} » à indiquer", s.label));
                }
                if !t.lots.iter().any(|l| l.segments.contains(&s.id)) {
                    errs.push(format!("{at} : le tronçon « {} » n'est desservi par aucun lot", s.label));
                }
            }
            for l in &t.lots {
                if self.member(&l.member).is_none() {
                    errs.push(format!("{at} : propriétaire « {} » inconnu", l.member));
                }
                if l.dwellings == 0 {
                    errs.push(format!("{at} : lot de « {} » sans logement", l.member));
                }
                if l.segments.is_empty() {
                    errs.push(format!("{at} : lot de « {} » sans tronçon", l.member));
                }
                for s in &l.segments {
                    if !segs.contains(s) {
                        errs.push(format!("{at} : lot de « {} » : tronçon « {s} » inconnu", l.member));
                    }
                }
            }
        }
        errs
    }

    pub fn member(&self, id: &str) -> Option<&Member> {
        self.members.iter().find(|m| m.id == id)
    }

    pub fn category(&self, id: &str) -> Option<&Category> {
        self.categories.iter().find(|c| c.id == id)
    }

}

impl Year {
    pub fn load(path: &Path) -> Result<Self> {
        let s = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
        serde_json::from_str(&s).with_context(|| path.display().to_string())
    }

    /// Atomic write: a crash never leaves a half-written file.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)? + "\n")?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

/// A list written as a single value when it has one element (files keep their earlier form).
mod one_or_many {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &[String], s: S) -> Result<S::Ok, S::Error> {
        match v {
            [one] => one.serialize(s),
            many => many.serialize(s),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum OneOrMany {
            One(String),
            Many(Vec<String>),
        }
        Ok(match OneOrMany::deserialize(d)? {
            OneOrMany::One(s) => vec![s],
            OneOrMany::Many(v) => v,
        })
    }
}
