//! The accounting rules. Every number the app shows comes from here.

use crate::model::*;
use anyhow::{Result, bail};
use rust_decimal::{Decimal, RoundingStrategy};
use chrono::{Datelike, NaiveDate};
use std::collections::{BTreeMap, BTreeSet};

/// Millièmes per member, unrounded (they sum to exactly 1000 up to Decimal precision).
///
/// Rule: each segment's cost is split by length (segment / total length), then equally between
/// the dwellings of the lots using that segment.
pub fn shares(assoc: &Association) -> Result<BTreeMap<MemberId, Decimal>> {
    table_shares(&assoc.shares)
}

/// Millièmes of one share table (see `shares`).
pub fn table_shares(table: &ShareTable) -> Result<BTreeMap<MemberId, Decimal>> {
    let total_len: Decimal = table.segments.iter().map(|s| s.length_m).sum();
    let mut out = BTreeMap::new();
    for seg in &table.segments {
        let users: Vec<&Lot> = table.lots.iter().filter(|l| l.segments.contains(&seg.id)).collect();
        let dwellings: u32 = users.iter().map(|l| l.dwellings).sum();
        if dwellings == 0 {
            bail!("le tronçon « {} » n'est utilisé par aucun lot", seg.label);
        }
        for lot in users {
            *out.entry(lot.member.clone()).or_insert(Decimal::ZERO) +=
                Decimal::ONE_THOUSAND * seg.length_m / total_len * Decimal::from(lot.dwellings)
                    / Decimal::from(dwellings);
        }
    }
    Ok(out)
}

/// Split `total` by `weights` into cents that add up exactly to `total` (largest remainder).
/// No "arrondis sur répartition" line needed.
pub fn allocate(total: Money, weights: &BTreeMap<MemberId, Decimal>) -> BTreeMap<MemberId, Money> {
    let sum: Decimal = weights.values().sum();
    let cents = (total * Decimal::ONE_HUNDRED).round();
    let mut parts: Vec<(&MemberId, Decimal, Decimal)> = weights
        .iter()
        .map(|(m, w)| {
            let exact = cents * w / sum;
            let floor = exact.floor();
            (m, floor, exact - floor)
        })
        .collect();
    let mut left = cents - parts.iter().map(|p| p.1).sum::<Decimal>();
    // biggest remainders get the leftover cents; ties broken by member id for determinism
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by(|&a, &b| parts[b].2.cmp(&parts[a].2).then(parts[a].0.cmp(parts[b].0)));
    for i in order {
        if left <= Decimal::ZERO {
            break;
        }
        parts[i].1 += Decimal::ONE;
        left -= Decimal::ONE;
    }
    parts.into_iter().map(|(m, c, _)| (m.clone(), c / Decimal::ONE_HUNDRED)).collect()
}

/// Every problem that would make the figures wrong. Empty = consistent.
pub fn validate(assoc: &Association, y: &Year) -> Vec<String> {
    let mut errs = Vec::new();
    let open: Vec<&str> = y.opening.payables.iter().map(|p| p.id.as_str()).collect();
    let mut settled = std::collections::HashSet::new();
    let mut documents = std::collections::HashSet::new();
    for e in &y.entries {
        for d in &e.documents {
            if !documents.insert(d) {
                errs.push(format!("justificatif « {d} » rattaché à plusieurs opérations"));
            }
        }
        if e.amount.is_zero() {
            errs.push(format!("« {} » : montant nul", e.label));
        }
        if e.date.year() != y.year {
            errs.push(format!("« {} » : date {} hors de l'exercice {}", e.label, e.date.format("%d/%m/%Y"), y.year));
        }
        for p in &e.settles {
            if !settled.insert(p) {
                errs.push(format!("dette « {p} » réglée deux fois"));
            }
        }
        // one payment for several debts: one budget line, so the difference has a single home
        let cats: std::collections::BTreeSet<&str> =
            y.opening.payables.iter().filter(|p| e.settles.contains(&p.id)).map(|p| p.category.as_str()).collect();
        if cats.len() > 1 {
            errs.push(format!("« {} » : les dettes réglées ensemble doivent être du même poste", e.label));
        }
        match e.kind() {
            Err(err) => errs.push(err.to_string()),
            Ok(EntryKind::Payment(m)) if assoc.member(m).is_none() => {
                errs.push(format!("propriétaire inconnu « {m} » ({})", e.label))
            }
            Ok(EntryKind::Expense(c)) if assoc.category(c).is_none() => {
                errs.push(format!("catégorie inconnue « {c} » ({})", e.label))
            }
            Ok(EntryKind::Settlement(ps)) => {
                for p in ps.iter().filter(|p| !open.contains(&p.as_str())) {
                    errs.push(format!("dette « {p} » introuvable ({})", e.label))
                }
            }
            _ => {}
        }
    }
    let mut seen = std::collections::HashSet::new();
    for p in y.opening.payables.iter().chain(&y.payables) {
        if !seen.insert(&p.id) {
            errs.push(format!("dette « {} » en double", p.id));
        }
        if assoc.category(&p.category).is_none() {
            errs.push(format!("catégorie inconnue « {} » ({})", p.category, p.label));
        }
        if p.amount <= Decimal::ZERO {
            errs.push(format!("dette « {} » : montant à indiquer", p.label));
        }
    }
    for p in &y.payables {
        if p.exercice != y.year {
            errs.push(format!("dette « {} » : exercice {} au lieu de {}", p.label, p.exercice, y.year));
        }
    }
    for c in y.budget.keys() {
        if assoc.category(c).is_none() {
            errs.push(format!("catégorie de budget inconnue « {c} »"));
        }
    }
    for t in &y.transfers {
        for m in [&t.from, &t.to] {
            if assoc.member(m).is_none() {
                errs.push(format!("propriétaire inconnu « {m} » (transfert « {} »)", t.label));
            }
        }
        if t.from == t.to || t.amount <= Decimal::ZERO {
            errs.push(format!("transfert « {} » : deux propriétaires différents et un montant positif", t.label));
        }
    }
    if let Err(e) = table_shares(&assoc.shares) {
        errs.push(e.to_string());
    }
    errs
}

/// Expenses of the fiscal year per category ("réalisé"):
/// paid expenses + payables of this year + corrections when older payables are paid
/// for a different amount than estimated (the difference lands in the year it is paid; one payment
/// may settle several payables of the same budget line: the difference is with their total).
pub fn realized(y: &Year) -> BTreeMap<CategoryId, Money> {
    let mut out = BTreeMap::new();
    for e in &y.entries {
        if let Some(c) = &e.category {
            *out.entry(c.clone()).or_insert(Decimal::ZERO) -= e.amount;
            continue;
        }
        let debts: Vec<&Payable> = y.opening.payables.iter().filter(|p| e.settles.contains(&p.id)).collect();
        if let Some(first) = debts.first() {
            let estimated: Money = debts.iter().map(|p| p.amount).sum();
            *out.entry(first.category.clone()).or_insert(Decimal::ZERO) += -e.amount - estimated;
        }
    }
    for p in &y.payables {
        *out.entry(p.category.clone()).or_insert(Decimal::ZERO) += p.amount;
    }
    out
}

pub fn payments(y: &Year) -> BTreeMap<MemberId, Money> {
    let mut out = BTreeMap::new();
    for e in &y.entries {
        if let Some(m) = &e.member {
            *out.entry(m.clone()).or_insert(Decimal::ZERO) += e.amount;
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct Closing {
    pub realized: BTreeMap<CategoryId, Money>,
    pub total: Money,
    /// Share of the realized expenses charged to each member.
    pub charges: BTreeMap<MemberId, Money>,
    /// opening + payments ± transfers − charge.
    pub balances: BTreeMap<MemberId, Money>,
    pub bank: Money,
    pub open_payables: Vec<Payable>,
}

impl Closing {
    /// bank − member balances − debts. Must stay identical from one year to the next:
    /// a change means an entry is missing or wrong.
    pub fn gap(&self) -> Money {
        self.bank
            - self.balances.values().sum::<Decimal>()
            - self.open_payables.iter().map(|p| p.amount).sum::<Decimal>()
    }
}

pub fn opening_gap(y: &Year) -> Money {
    y.opening.bank
        - y.opening.members.values().sum::<Decimal>()
        - y.opening.payables.iter().map(|p| p.amount).sum::<Decimal>()
}

pub fn close(assoc: &Association, y: &Year) -> Result<Closing> {
    let errs = validate(assoc, y);
    if !errs.is_empty() {
        bail!("{}", errs.join("\n"));
    }
    let realized = realized(y);
    let total: Money = realized.values().sum();
    let charges = allocate(total, &shares(assoc)?);
    let mut balances = current_balances(y);
    for (m, v) in charges.iter() {
        *balances.entry(m.clone()).or_insert(Decimal::ZERO) -= v;
    }
    let settled: Vec<&str> = y.entries.iter().flat_map(|e| &e.settles).map(String::as_str).collect();
    let open_payables = y
        .opening
        .payables
        .iter()
        .filter(|p| !settled.contains(&p.id.as_str()))
        .chain(&y.payables)
        .cloned()
        .collect();
    Ok(Closing {
        realized,
        total,
        charges,
        balances,
        bank: y.opening.bank + y.entries.iter().map(|e| e.amount).sum::<Decimal>(),
        open_payables,
    })
}

/// Opening of the following year: bank, member balances and debts at the end of this one.
pub fn opening_of(c: &Closing) -> Opening {
    Opening {
        bank: c.bank,
        // members with nothing left are not carried over
        members: c.balances.iter().filter(|(_, v)| !v.is_zero()).map(|(m, v)| (m.clone(), *v)).collect(),
        payables: c.open_payables.clone(),
    }
}

/// The following year, from a closing, with a starting budget.
pub fn next_year(y: &Year, c: &Closing, budget: BTreeMap<CategoryId, Money>) -> Year {
    Year {
        year: y.year + 1,
        closed: false,
        ag_date: None,
        opening: opening_of(c),
        budget,
        entries: vec![],
        payables: vec![],
        transfers: vec![],
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub member: MemberId,
    pub permille: Decimal,
    /// Member's share of the budget.
    pub share: Money,
    /// Credit (+) or debt (−) on the member's account when the call is made.
    pub balance: Money,
    /// What the member is asked to pay: share − credit (never below zero).
    pub due: Money,
}

/// Members concerned by year `y`: those with a share, plus anyone with a balance at 1 January
/// or a movement during the year (a former owner who still owes or is owed money).
pub fn members_of_year(assoc: &Association, y: &Year) -> Result<BTreeSet<MemberId>> {
    let mut out: BTreeSet<MemberId> = shares(assoc)?.into_keys().collect();
    out.extend(y.opening.members.iter().filter(|(_, v)| !v.is_zero()).map(|(m, _)| m.clone()));
    out.extend(y.entries.iter().filter_map(|e| e.member.clone()));
    out.extend(y.transfers.iter().flat_map(|t| [t.from.clone(), t.to.clone()]));
    Ok(out)
}

/// Call for payment of year `y` (its budget), given payments and transfers recorded so far.
/// A member without a lot this year has a zero share: only their debt is called.
pub fn calls(assoc: &Association, y: &Year) -> Result<Vec<Call>> {
    let mil = shares(assoc)?;
    let share = allocate(y.budget.values().sum(), &mil);
    let balances = current_balances(y);
    Ok(members_of_year(assoc, y)?
        .into_iter()
        .map(|m| {
            let s = share.get(&m).copied().unwrap_or_default();
            let balance = balances.get(&m).copied().unwrap_or_default();
            Call {
                permille: mil
                    .get(&m)
                    .map(|w| w.round_dp_with_strategy(3, RoundingStrategy::MidpointAwayFromZero))
                    .unwrap_or_default(),
                share: s,
                balance,
                due: (s - balance).max(Decimal::ZERO),
                member: m,
            }
        })
        .collect())
}

/// A member's movements during the year, by date: payments (+) and transfers (±).
pub fn movements(y: &Year, member: &str) -> Vec<(NaiveDate, String, Money)> {
    let mut out: Vec<_> = y
        .entries
        .iter()
        .filter(|e| e.member.as_deref() == Some(member))
        .map(|e| (e.date, "Votre règlement".to_string(), e.amount))
        .chain(y.transfers.iter().filter_map(|t| {
            if t.from == member {
                Some((t.date, t.label.clone(), -t.amount))
            } else if t.to == member {
                Some((t.date, t.label.clone(), t.amount))
            } else {
                None
            }
        }))
        .collect();
    out.sort_by_key(|m| m.0);
    out
}

/// Balances right now: opening + payments received so far ± transfers.
pub fn current_balances(y: &Year) -> BTreeMap<MemberId, Money> {
    let mut b = y.opening.members.clone();
    for (m, v) in payments(y) {
        *b.entry(m).or_insert(Decimal::ZERO) += v;
    }
    for t in &y.transfers {
        *b.entry(t.from.clone()).or_insert(Decimal::ZERO) -= t.amount;
        *b.entry(t.to.clone()).or_insert(Decimal::ZERO) += t.amount;
    }
    b
}
