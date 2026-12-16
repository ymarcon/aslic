//! Import of the bank movements typed in the "Compta" layout:
//! Propriétaire, Date, Libellé, Dépenses, Versements, Qualification (comma or semicolon separated).

use crate::model::*;
use anyhow::{Context, Result, bail};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use std::str::FromStr;

pub const PAYMENT: &str = "Règlement copro";

#[derive(Debug, Default)]
pub struct Import {
    pub entries: Vec<Entry>,
    pub payables: Vec<Payable>,
    /// (line number, message): rows not imported.
    pub errors: Vec<(usize, String)>,
}

/// Lowercase, accents and spaces stripped: "Règlement  copro" == "reglement copro".
pub fn norm(s: &str) -> String {
    s.chars()
        .filter_map(|c| match c {
            'à' | 'â' | 'ä' | 'À' | 'Â' => Some('a'),
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' => Some('e'),
            'î' | 'ï' => Some('i'),
            'ô' | 'ö' => Some('o'),
            'ù' | 'û' | 'ü' => Some('u'),
            'ç' => Some('c'),
            c if c.is_whitespace() => None,
            c => Some(c.to_ascii_lowercase()),
        })
        .collect()
}

/// "1 386,53 €", "1386.53", "-4,07" → Decimal. Empty → None.
pub fn parse_amount(s: &str) -> Result<Option<Decimal>> {
    let mut t: String = s.chars().filter(|c| !c.is_whitespace() && *c != '€').collect();
    if t.is_empty() {
        return Ok(None);
    }
    if t.contains(',') {
        t = t.replace('.', "").replace(',', ".");
    }
    Ok(Some(Decimal::from_str(&t).with_context(|| format!("montant illisible « {s} »"))?))
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    let s = s.trim();
    ["%d/%m/%Y", "%Y-%m-%d", "%d/%m/%y", "%d.%m.%Y"]
        .iter()
        .find_map(|f| NaiveDate::parse_from_str(s, f).ok())
}

pub fn parse(csv_text: &str, assoc: &Association, year: &Year) -> Result<Import> {
    let first = csv_text.lines().next().unwrap_or_default();
    let delim = if first.matches(';').count() > first.matches(',').count() { b';' } else { b',' };
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delim)
        .flexible(true)
        .from_reader(csv_text.as_bytes());
    let headers: Vec<String> = rdr.headers()?.iter().map(norm).collect();
    let col = |name: &str| -> Result<usize> {
        headers
            .iter()
            .position(|h| h.starts_with(name))
            .with_context(|| format!("colonne « {name} » absente de l'en-tête"))
    };
    let (c_member, c_date, c_label, c_out, c_in, c_cat) = (
        col("proprietaire")?,
        col("date")?,
        col("libelle")?,
        col("depense")?,
        col("versement")?,
        col("qualification")?,
    );
    let mut out = Import::default();
    for (i, rec) in rdr.records().enumerate() {
        let line = i + 2;
        let rec = rec?;
        let get = |c: usize| rec.get(c).unwrap_or("").trim();
        match row(assoc, year, get(c_member), get(c_date), get(c_label), get(c_out), get(c_in), get(c_cat)) {
            Ok(Row::Skip) => {}
            Ok(Row::Entry(e)) => out.entries.push(e),
            Ok(Row::Payable(p)) => out.payables.push(p),
            Err(e) => out.errors.push((line, e.to_string())),
        }
    }
    Ok(out)
}

enum Row {
    Skip,
    Entry(Entry),
    Payable(Payable),
}

#[allow(clippy::too_many_arguments)]
fn row(
    assoc: &Association,
    year: &Year,
    member: &str,
    date: &str,
    label: &str,
    out: &str,
    inc: &str,
    cat: &str,
) -> Result<Row> {
    let (out, inc) = (parse_amount(out)?, parse_amount(inc)?);
    if out.is_none() && inc.is_none() {
        return Ok(Row::Skip);
    }
    let amount = inc.unwrap_or_default() - out.unwrap_or_default();
    let mut label = label.split_whitespace().collect::<Vec<_>>().join(" ");
    let parsed_date = parse_date(date);

    // a dated bank line is never lost: if it cannot be assigned, it comes in "à affecter"
    let entry = |label: String, how: Result<(Option<String>, Option<String>, Option<String>)>| -> Result<Row> {
        let date = parsed_date.with_context(|| format!("« {label} » : date « {date} » illisible"))?;
        let (member, category, settles, note) = match how {
            Ok((m, c, p)) => (m, c, p, None),
            Err(e) => (None, None, None, Some(e.to_string())),
        };
        let label = if label.is_empty() { "(sans libellé)".to_string() } else { label };
        Ok(Row::Entry(Entry { date, label, amount, member, category, settles: settles.into_iter().collect(), note, documents: vec![] }))
    };

    if norm(cat) == norm(PAYMENT) || (!member.is_empty() && amount > Decimal::ZERO) {
        let m = assoc.members.iter().find(|m| !member.is_empty() && norm(&m.id) == norm(member));
        let how = m
            .map(|m| (Some(m.id.clone()), None, None))
            .with_context(|| if member.is_empty() { "propriétaire non indiqué".into() } else { format!("propriétaire « {member} » inconnu") });
        return entry(label, how);
    }

    // "Revêtement route 2024": expense of an earlier year → pays an open payable.
    let (cat_label, exercice) = match cat.rsplit_once(' ') {
        Some((l, y)) if y.len() == 4 && y.parse::<i32>().is_ok_and(|y| y < year.year) => (l, y.parse().unwrap()),
        _ => (cat, year.year),
    };
    let category = assoc.categories.iter().find(|c| norm(&c.label) == norm(cat_label) || norm(&c.id) == norm(cat_label));
    let Some(category) = category else {
        let why = if cat.is_empty() { "poste non indiqué".to_string() } else { format!("poste « {cat} » inconnu") };
        if parsed_date.is_none() {
            bail!("« {label} » : {why}, et pas de date");
        }
        return entry(label, Err(anyhow::anyhow!(why)));
    };
    if label.is_empty() {
        label = category.label.clone();
    }

    if parsed_date.is_none() {
        // no date: not paid yet. Already owed from an earlier year → nothing new.
        if year.opening.payables.iter().any(|p| norm(&p.label) == norm(&label)) {
            return Ok(Row::Skip);
        }
        // otherwise a debt of this year
        return Ok(Row::Payable(Payable {
            id: format!("{}-{}", year.year, norm(&label)),
            label,
            category: category.id.clone(),
            exercice: year.year,
            amount: -amount,
        }));
    }

    if exercice < year.year {
        let candidates: Vec<&Payable> = year
            .opening
            .payables
            .iter()
            .filter(|p| p.category == category.id && p.exercice == exercice)
            .collect();
        let found = match candidates.as_slice() {
            [p] => Some(*p),
            many => many.iter().find(|p| p.amount == -amount).copied(),
        };
        let how = found
            .map(|p| (None, None, Some(p.id.clone())))
            .with_context(|| format!("aucune dette {exercice} « {} » à régler", category.label));
        return entry(label, how);
    }
    entry(label, Ok((None, Some(category.id.clone()), None)))
}

/// Add what is not already there (same date, label, amount; same payable id). Returns (entries, payables) added.
pub fn merge(year: &mut Year, imp: Import) -> Result<(usize, usize)> {
    if year.closed {
        bail!("l'exercice {} est clôturé", year.year);
    }
    let (mut ne, mut np) = (0, 0);
    for e in imp.entries {
        if !year.entries.iter().any(|x| x.date == e.date && x.label == e.label && x.amount == e.amount) {
            year.entries.push(e);
            ne += 1;
        }
    }
    for p in imp.payables {
        if !year.payables.iter().any(|x| x.id == p.id) {
            year.payables.push(p);
            np += 1;
        }
    }
    Ok((ne, np))
}
