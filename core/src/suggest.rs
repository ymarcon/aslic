//! Suggested assignment for a bank line "à affecter", from its amount.
//!
//! Rules, strongest first (the first that applies wins):
//! 1. an expense within 5 % of an open debt from an earlier year (the final invoice often differs a
//!    little from the estimate) → settles it; the closest, then the oldest (paying one or another of
//!    equal debts changes no balance);
//! 2. a payment whose description names exactly one owner (a word of their name or identifier)
//!    → that owner;
//! 3. a payment of exactly what one owner still has to pay this year → that owner;
//! 4. the closest assigned line of this year or an earlier one: same direction (in / out), amount
//!    within 10 % (recurring costs drift a little from year to year), ties broken by words shared
//!    with the description, then by the most recent → the same assignment. Owners often pay the
//!    same amount: when the best match could be several owners, nothing is suggested (crediting
//!    the wrong owner is worse than no suggestion).
//!
//! Only a suggestion: nothing is assigned until the treasurer accepts it.

use crate::compta;
use crate::import::norm;
use crate::model::*;
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Suggestion {
    /// The line with this assignment set (what accepting saves).
    pub entry: Entry,
    /// Shown to the treasurer: what was assigned and why.
    pub label: String,
    pub why: String,
}

/// Words of a description that can identify a payee (not numbers, not bank boilerplate).
fn words(label: &str) -> BTreeSet<String> {
    const COMMON: [&str; 12] = ["vir", "inst", "rem", "chq", "cheque", "prlv", "sepa", "fact", "mme", "mlle", "charges", "appel"];
    label
        .split(|c: char| !c.is_alphanumeric())
        .map(norm)
        .filter(|w| w.len() >= 3 && !w.chars().all(|c| c.is_ascii_digit()) && !COMMON.contains(&w.as_str()))
        .collect()
}

fn mine_words(e: &Entry) -> BTreeSet<String> {
    words(&e.label)
}

/// `history`: earlier years (any order), used for rule 3 with this year's assigned lines.
pub fn suggest(assoc: &Association, y: &Year, history: &[Year], e: &Entry) -> Option<Suggestion> {
    if !e.is_unassigned() || e.amount.is_zero() {
        return None;
    }
    let eur = crate::letters::eur;
    let with = |member: Option<String>, category: Option<String>, settles: Option<String>| Entry {
        member,
        category,
        settles: settles.into_iter().collect(),
        note: None,
        ..e.clone()
    };

    // 1. an open debt of about that amount, not paid yet this year
    if e.amount < Decimal::ZERO {
        let paid: BTreeSet<&String> = y.entries.iter().flat_map(|x| &x.settles).collect();
        let gap = |p: &Payable| ((p.amount + e.amount).abs() / p.amount.max(-e.amount)).to_f64().unwrap_or(1.0);
        let best = y
            .opening
            .payables
            .iter()
            .filter(|p| !paid.contains(&p.id) && p.amount > Decimal::ZERO && gap(p) <= 0.05)
            .min_by(|a, b| gap(a).total_cmp(&gap(b)).then(a.exercice.cmp(&b.exercice)));
        if let Some(p) = best {
            let same = y.opening.payables.iter().filter(|q| !paid.contains(&q.id) && q.amount == p.amount).count();
            let mut notes = vec![];
            if p.amount != -e.amount {
                notes.push(format!("écart {}", eur(-e.amount - p.amount)));
            }
            if same > 1 {
                notes.push(format!("{same} dettes de ce montant : la plus ancienne"));
            }
            let kind = if p.amount == -e.amount { "même montant que" } else { "montant proche de" };
            let notes = if notes.is_empty() { String::new() } else { format!(" ({})", notes.join(" ; ")) };
            let why = format!("{kind} la dette {} de {}{notes}", p.exercice, eur(p.amount));
            return Some(Suggestion {
                entry: with(None, None, Some(p.id.clone())),
                label: format!("Règlement de la dette « {} »", p.label),
                why,
            });
        }
    }

    // 2. the description names one owner
    if e.amount > Decimal::ZERO {
        let named: Vec<(&Member, usize)> = assoc
            .members
            .iter()
            .map(|m| (m, mine_words(e).intersection(&words(&format!("{} {}", m.id, m.name))).count()))
            .filter(|(_, n)| *n > 0)
            .collect();
        let top = named.iter().map(|(_, n)| *n).max().unwrap_or(0);
        if let [(m, _)] = named.iter().filter(|(_, n)| *n == top).collect::<Vec<_>>().as_slice() {
            return Some(Suggestion {
                entry: with(Some(m.id.clone()), None, None),
                label: m.name.clone(),
                why: "son nom figure dans le libellé".into(),
            });
        }
    }

    // 3. exactly what an owner still has to pay
    if e.amount > Decimal::ZERO
        && let Ok(calls) = compta::calls(assoc, y)
    {
        let due: Vec<&compta::Call> = calls.iter().filter(|c| c.due == e.amount).collect();
        if let [c] = due.as_slice()
            && let Some(m) = assoc.member(&c.member)
        {
            return Some(Suggestion {
                entry: with(Some(m.id.clone()), None, None),
                label: m.name.clone(),
                why: format!("montant égal à son reste à payer ({})", eur(c.due)),
            });
        }
    }

    // 4. the closest assigned line, this year first then earlier years
    let mine = mine_words(e);
    let target = e.amount.abs().to_f64()?;
    let mut best: Option<(f64, i32, &Entry)> = None;
    for (year, x) in std::iter::once(y).chain(history).flat_map(|h| h.entries.iter().map(move |x| (h.year, x))) {
        if x.is_unassigned() || !x.settles.is_empty() || (x.amount > Decimal::ZERO) != (e.amount > Decimal::ZERO) {
            continue;
        }
        // the assignment must still make sense this year
        let usable = x.member.as_ref().is_some_and(|m| assoc.member(m).is_some())
            || x.category.as_ref().is_some_and(|c| assoc.category(c).is_some());
        let amount = x.amount.abs().to_f64()?;
        let closeness = 1.0 - (target - amount).abs() / target.max(amount);
        if !usable || closeness < 0.9 {
            continue;
        }
        let shared = mine.intersection(&words(&x.label)).count() as f64;
        let score = closeness + 0.05 * shared;
        if best.is_none_or(|(s, yr, _)| score > s || (score == s && year > yr)) {
            best = Some((score, year, x));
        }
    }
    let (top, _, x) = best?;
    // several owners as close as the best one, and the wording does not tell them apart: no guess
    if x.member.is_some() {
        let rivals: BTreeSet<&String> = std::iter::once(y)
            .chain(history)
            .flat_map(|h| &h.entries)
            .filter(|o| o.member.is_some() && o.member != x.member && (o.amount > Decimal::ZERO) == (e.amount > Decimal::ZERO))
            .filter(|o| {
                let amount = o.amount.abs().to_f64().unwrap_or(0.0);
                let closeness = 1.0 - (target - amount).abs() / target.max(amount);
                closeness + 0.05 * mine.intersection(&words(&o.label)).count() as f64 >= top - 1e-9
            })
            .filter_map(|o| o.member.as_ref())
            .collect();
        if !rivals.is_empty() {
            return None;
        }
    }
    let (label, entry) = match (&x.member, &x.category) {
        (Some(m), _) => (assoc.member(m)?.name.clone(), with(Some(m.clone()), None, None)),
        (_, Some(c)) => (assoc.category(c)?.label.clone(), with(None, Some(c.clone()), None)),
        _ => return None,
    };
    let kind = if x.amount == e.amount { "même montant que" } else { "montant proche de" };
    Some(Suggestion { entry, label, why: format!("{kind} « {} » du {} ({})", x.label, x.date.format("%d/%m/%Y"), eur(x.amount)) })
}
