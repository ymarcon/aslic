//! The accounting rules. Every number the app shows comes from here.

use crate::model::*;
use anyhow::{Result, bail};
use rust_decimal::{Decimal, RoundingStrategy};
use std::collections::BTreeMap;

/// Millièmes per member for `year`, unrounded (they sum to exactly 1000 up to Decimal precision).
///
/// Rule: each segment's cost is split by length (segment / total length), then equally between
/// the dwellings of the lots using that segment.
pub fn shares(assoc: &Association, year: i32) -> Result<BTreeMap<MemberId, Decimal>> {
    let table = assoc.share_table(year)?;
    let total_len: Decimal = assoc.segments.iter().map(|s| s.length_m).sum();
    let mut out = BTreeMap::new();
    for seg in &assoc.segments {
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
    for e in &y.entries {
        match e.kind() {
            Err(err) => errs.push(err.to_string()),
            Ok(EntryKind::Payment(m)) if assoc.member(m).is_none() => {
                errs.push(format!("propriétaire inconnu « {m} » ({})", e.label))
            }
            Ok(EntryKind::Expense(c)) if assoc.category(c).is_none() => {
                errs.push(format!("catégorie inconnue « {c} » ({})", e.label))
            }
            Ok(EntryKind::Settlement(p)) if !open.contains(&p) => {
                errs.push(format!("dette « {p} » introuvable ({})", e.label))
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
    }
    for c in y.budget.keys() {
        if assoc.category(c).is_none() {
            errs.push(format!("catégorie de budget inconnue « {c} »"));
        }
    }
    if let Err(e) = assoc.share_table(y.year) {
        errs.push(e.to_string());
    }
    errs
}

/// Expenses of the fiscal year per category ("réalisé"):
/// paid expenses + payables of this year + corrections when an older payable is paid
/// for a different amount than estimated (the difference lands in the year it is paid).
pub fn realized(y: &Year) -> BTreeMap<CategoryId, Money> {
    let mut out = BTreeMap::new();
    for e in &y.entries {
        match (&e.category, &e.settles) {
            (Some(c), _) => *out.entry(c.clone()).or_insert(Decimal::ZERO) -= e.amount,
            (_, Some(id)) => {
                if let Some(p) = y.opening.payables.iter().find(|p| &p.id == id) {
                    *out.entry(p.category.clone()).or_insert(Decimal::ZERO) += -e.amount - p.amount;
                }
            }
            _ => {}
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
    /// opening + payments − charge.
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
    let charges = allocate(total, &shares(assoc, y.year)?);
    let paid = payments(y);
    let mut balances = y.opening.members.clone();
    for (m, v) in paid.iter() {
        *balances.entry(m.clone()).or_insert(Decimal::ZERO) += v;
    }
    for (m, v) in charges.iter() {
        *balances.entry(m.clone()).or_insert(Decimal::ZERO) -= v;
    }
    let settled: Vec<&str> = y.entries.iter().filter_map(|e| e.settles.as_deref()).collect();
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

/// Opening of the following year, from a closing.
pub fn next_year(y: &Year, c: &Closing, budget: BTreeMap<CategoryId, Money>) -> Year {
    Year {
        year: y.year + 1,
        closed: false,
        ag_date: None,
        opening: Opening {
            bank: c.bank,
            members: c.balances.clone(),
            payables: c.open_payables.clone(),
        },
        budget,
        entries: vec![],
        payables: vec![],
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

/// Call for payment for `budget_year`, given each member's current balance.
pub fn calls(
    assoc: &Association,
    budget_year: i32,
    budget: &BTreeMap<CategoryId, Money>,
    balances: &BTreeMap<MemberId, Money>,
) -> Result<Vec<Call>> {
    let mil = shares(assoc, budget_year)?;
    let share = allocate(budget.values().sum(), &mil);
    Ok(mil
        .iter()
        .map(|(m, &w)| {
            let balance = balances.get(m).copied().unwrap_or_default();
            Call {
                member: m.clone(),
                permille: w.round_dp_with_strategy(3, RoundingStrategy::MidpointAwayFromZero),
                share: share[m],
                balance,
                due: (share[m] - balance).max(Decimal::ZERO),
            }
        })
        .collect())
}

/// Balances right now: opening + payments received so far.
pub fn current_balances(y: &Year) -> BTreeMap<MemberId, Money> {
    let mut b = y.opening.members.clone();
    for (m, v) in payments(y) {
        *b.entry(m).or_insert(Decimal::ZERO) += v;
    }
    b
}
