//! Year export as an XLSX workbook (values computed by `compta`, no formulas: the figures
//! cannot drift from the app's).

use crate::compta;
use crate::model::*;
use anyhow::{Result, bail};
use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook, Worksheet};
use std::path::Path;

enum Cell {
    Text(String),
    Money(Decimal),
    Number(Decimal),
    Date(NaiveDate),
    Empty,
}
use Cell::*;

fn text(s: impl Into<String>) -> Cell {
    Text(s.into())
}

struct Formats {
    head: Format,
    money: Format,
    money_bold: Format,
    number: Format,
    date: Format,
    bold: Format,
    plain: Format,
}

/// Header row, data rows, optional bold total row; columns sized to their content.
fn sheet(ws: &mut Worksheet, f: &Formats, headers: &[&str], rows: &[Vec<Cell>], total: Option<Vec<Cell>>) -> Result<()> {
    let mut widths: Vec<usize> = headers.iter().map(|h| h.chars().count()).collect();
    for (c, h) in headers.iter().enumerate() {
        ws.write_string_with_format(0, c as u16, *h, &f.head)?;
    }
    let all = rows.iter().map(|r| (r, false)).chain(total.as_ref().map(|t| (t, true)));
    for (i, (row, bold)) in all.enumerate() {
        let r = i as u32 + 1;
        for (c, cell) in row.iter().enumerate() {
            let col = c as u16;
            let len = match cell {
                Text(s) => {
                    ws.write_string_with_format(r, col, s, if bold { &f.bold } else { &f.plain })?;
                    s.lines().map(|l| l.chars().count()).max().unwrap_or(0)
                }
                Money(v) => {
                    ws.write_number_with_format(r, col, v.to_f64().unwrap_or(0.0), if bold { &f.money_bold } else { &f.money })?;
                    14
                }
                Number(v) => {
                    ws.write_number_with_format(r, col, v.to_f64().unwrap_or(0.0), &f.number)?;
                    10
                }
                Date(d) => {
                    let x = ExcelDateTime::from_ymd(d.year() as u16, d.month() as u8, d.day() as u8)?;
                    ws.write_datetime_with_format(r, col, &x, &f.date)?;
                    11
                }
                Empty => 0,
            };
            if c < widths.len() {
                widths[c] = widths[c].max(len);
            }
        }
    }
    for (c, w) in widths.iter().enumerate() {
        ws.set_column_width(c as u16, (*w).min(60) as f64 + 2.0)?;
    }
    ws.set_freeze_panes(1, 0)?;
    Ok(())
}

/// Write the workbook of year `y`. `provisional`: accounts not yet approved by the AG.
pub fn write_xlsx(assoc: &Association, y: &Year, provisional: bool, path: &Path) -> Result<()> {
    let errs = compta::validate(assoc, y);
    if !errs.is_empty() {
        bail!("{}", errs.join("\n"));
    }
    let c = compta::close(assoc, y)?;
    let calls = compta::calls(assoc, y)?;
    let paid = compta::payments(y);
    let zero = Decimal::ZERO;
    let f = Formats {
        head: Format::new().set_bold().set_background_color("#EEF2F6").set_border_bottom(rust_xlsxwriter::FormatBorder::Thin),
        money: Format::new().set_num_format("#,##0.00 €"),
        money_bold: Format::new().set_num_format("#,##0.00 €").set_bold(),
        number: Format::new().set_num_format("0.000"),
        date: Format::new().set_num_format("dd/mm/yyyy"),
        bold: Format::new().set_bold(),
        plain: Format::new().set_text_wrap(),
    };
    let mut wb = Workbook::new();
    let year = y.year;

    // Synthèse
    let status = match (y.closed, provisional) {
        (false, _) => "en cours".to_string(),
        (true, true) => "clôturé, comptes non encore approuvés en AG".to_string(),
        (true, false) => "clôturé, comptes approuvés en AG".to_string(),
    };
    let debts: Decimal = c.open_payables.iter().map(|p| p.amount).sum();
    let rows = vec![
        vec![text("Association"), text(&assoc.name)],
        vec![text("Exercice"), text(format!("{year} ({status})"))],
        vec![text("Budget voté en AG le"), y.ag_date.map(Date).unwrap_or(text("non voté (projet)"))],
        vec![text("Banque au 1er janvier"), Money(y.opening.bank)],
        vec![text("Banque (opérations saisies)"), Money(c.bank)],
        vec![text("Budget"), Money(y.budget.values().sum())],
        vec![text("Dépenses réalisées"), Money(c.total)],
        vec![text("Soldes des propriétaires (+ crédit / − dû)"), Money(c.balances.values().sum())],
        vec![text("Dettes fournisseurs"), Money(debts)],
        vec![text("Contrôle : banque − soldes − dettes"), Money(c.gap())],
        vec![text("Contrôle au 1er janvier"), Money(compta::opening_gap(y))],
    ];
    sheet(wb.add_worksheet().set_name("Synthèse")?, &f, &["Rubrique", "Valeur"], &rows, None)?;

    // Propriétaires
    let mut transfers = std::collections::BTreeMap::<&str, Decimal>::new();
    for t in &y.transfers {
        *transfers.entry(&t.from).or_default() -= t.amount;
        *transfers.entry(&t.to).or_default() += t.amount;
    }
    let rows: Vec<Vec<Cell>> = calls
        .iter()
        .map(|k| {
            let m = &k.member;
            let member = assoc.member(m);
            vec![
                text(m),
                text(member.map(|x| x.name.as_str()).unwrap_or(m)),
                text(member.map(|x| x.address.as_str()).unwrap_or("")),
                Number(k.permille),
                Money(*y.opening.members.get(m).unwrap_or(&zero)),
                Money(*paid.get(m).unwrap_or(&zero)),
                Money(*transfers.get(m.as_str()).unwrap_or(&zero)),
                Money(k.share),
                Money(k.due),
                Money(*c.charges.get(m).unwrap_or(&zero)),
                Money(*c.balances.get(m).unwrap_or(&zero)),
            ]
        })
        .collect();
    let s = |f: fn(&compta::Call) -> Decimal| Money(calls.iter().map(f).sum());
    let col = |map: &std::collections::BTreeMap<MemberId, Decimal>| Money(calls.iter().map(|k| *map.get(&k.member).unwrap_or(&zero)).sum());
    let total = vec![
        text("Total"), Empty, Empty, Number(compta::shares(assoc, year)?.values().sum::<Decimal>().round_dp(3)), // exact, not the sum of rounded values
        col(&y.opening.members), col(&paid), Money(transfers.values().sum()),
        s(|k| k.share), s(|k| k.due), col(&c.charges), col(&c.balances),
    ];
    sheet(
        wb.add_worksheet().set_name("Propriétaires")?,
        &f,
        &["Identifiant", "Nom", "Adresse", "Millièmes", "Solde au 1er janv.", "Versé", "Transferts",
          &format!("Appel {year}"), "Reste à payer", "Quote-part réalisée", "Solde fin d'exercice"],
        &rows,
        Some(total),
    )?;

    // Dépenses
    let rows: Vec<Vec<Cell>> = assoc
        .categories
        .iter()
        .map(|k| {
            let b = *y.budget.get(&k.id).unwrap_or(&zero);
            let r = *c.realized.get(&k.id).unwrap_or(&zero);
            vec![text(&k.group), text(&k.label), Money(b), Money(r), Money(b - r)]
        })
        .collect();
    let b: Decimal = y.budget.values().sum();
    sheet(
        wb.add_worksheet().set_name("Dépenses")?,
        &f,
        &["Rubrique", "Poste", &format!("Budget {year}"), &format!("Réalisé {year}"), "Écart"],
        &rows,
        Some(vec![text("Total"), Empty, Money(b), Money(c.total), Money(b - c.total)]),
    )?;

    // Opérations
    let mut entries: Vec<&Entry> = y.entries.iter().collect();
    entries.sort_by_key(|e| e.date);
    let rows: Vec<Vec<Cell>> = entries
        .iter()
        .map(|e| {
            let (kind, what) = match (&e.member, &e.category, &e.settles) {
                (Some(m), _, _) => ("Règlement copro", assoc.member(m).map(|x| x.name.clone()).unwrap_or(m.clone())),
                (_, Some(k), _) => ("Dépense", assoc.category(k).map(|x| x.label.clone()).unwrap_or(k.clone())),
                (_, _, Some(p)) => ("Règlement de dette", p.clone()),
                _ => ("", String::new()),
            };
            let out = if e.amount < zero { Money(-e.amount) } else { Empty };
            let inc = if e.amount > zero { Money(e.amount) } else { Empty };
            vec![Date(e.date), text(&e.label), text(kind), text(what), out, inc]
        })
        .collect();
    let out: Decimal = y.entries.iter().filter(|e| e.amount < zero).map(|e| -e.amount).sum();
    let inc: Decimal = y.entries.iter().filter(|e| e.amount > zero).map(|e| e.amount).sum();
    sheet(
        wb.add_worksheet().set_name("Opérations")?,
        &f,
        &["Date", "Libellé", "Type", "Affectation", "Dépenses", "Versements"],
        &rows,
        Some(vec![text("Total"), Empty, Empty, Empty, Money(out), Money(inc)]),
    )?;

    // Dettes
    let rows: Vec<Vec<Cell>> = c
        .open_payables
        .iter()
        .map(|p| {
            let cat = assoc.category(&p.category).map(|x| x.label.clone()).unwrap_or(p.category.clone());
            vec![text(&p.label), text(cat), text(p.exercice.to_string()), Money(p.amount)]
        })
        .collect();
    sheet(
        wb.add_worksheet().set_name("Dettes")?,
        &f,
        &["Libellé", "Poste", "Exercice", "Montant"],
        &rows,
        Some(vec![text("Total"), Empty, Empty, Money(debts)]),
    )?;

    // Transferts (only when used)
    if !y.transfers.is_empty() {
        let name = |m: &str| assoc.member(m).map(|x| x.name.clone()).unwrap_or(m.to_string());
        let rows: Vec<Vec<Cell>> = y
            .transfers
            .iter()
            .map(|t| vec![Date(t.date), text(&t.label), text(name(&t.from)), text(name(&t.to)), Money(t.amount)])
            .collect();
        sheet(wb.add_worksheet().set_name("Transferts")?, &f, &["Date", "Libellé", "De", "Vers", "Montant"], &rows, None)?;
    }

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    wb.save(path)?;
    Ok(())
}
