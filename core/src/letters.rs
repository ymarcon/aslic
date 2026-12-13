//! Letters to members as PDF: call for payment (appel de charges) and account statement (arrêté des comptes).
//! Rust prepares the figures; `templates/letter.typ` does the layout.

use crate::compta;
use crate::model::*;
use anyhow::{Context, Result, anyhow, bail};
use chrono::NaiveDate;
use rust_decimal::{Decimal, RoundingStrategy};
use serde_json::{Value, json};
use typst::foundations::{Dict, IntoValue};
use typst_as_lib::{TypstEngine, typst_kit_options::TypstKitFontOptions};

const COMMON: &str = include_str!("../templates/common.typ");
const TEMPLATE: &str = include_str!("../templates/letter.typ");
const SITUATION: &str = include_str!("../templates/situation.typ");
/// Carlito: free font with the metrics of Calibri, the font of the former spreadsheet letters (OFL, see fonts/OFL.txt).
const FONTS: [&[u8]; 4] = [
    include_bytes!("../fonts/Carlito-Regular.ttf"),
    include_bytes!("../fonts/Carlito-Bold.ttf"),
    include_bytes!("../fonts/Carlito-Italic.ttf"),
    include_bytes!("../fonts/Carlito-BoldItalic.ttf"),
];

/// "1 062,48 €" (narrow no-break space between thousands).
pub fn eur(x: Decimal) -> String {
    let x = x.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
    let s = format!("{:.2}", x.abs());
    let (int, dec) = s.split_once('.').unwrap();
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push('\u{202F}');
        }
        grouped.push(c);
    }
    format!("{}{grouped},{dec}\u{A0}€", if x < Decimal::ZERO { "−" } else { "" })
}

fn date(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}

fn lines(s: &str) -> Vec<&str> {
    s.lines().map(str::trim).filter(|l| !l.is_empty()).collect()
}

fn fill(text: &str, y: &Year) -> Result<String> {
    let mut t = text
        .replace("{annee}", &y.year.to_string())
        .replace("{annee_precedente}", &(y.year - 1).to_string());
    if t.contains("{date_ag}") {
        let ag = y.ag_date.with_context(|| format!("date de l'assemblée générale non renseignée pour {}", y.year))?;
        t = t.replace("{date_ag}", &date(ag));
    }
    Ok(t)
}

/// Amounts per budget/result group, in the order of the categories.
fn by_group(assoc: &Association, amounts: &std::collections::BTreeMap<CategoryId, Money>) -> (Vec<Value>, Decimal) {
    let mut groups: Vec<(String, Decimal)> = vec![];
    for c in &assoc.categories {
        let v = amounts.get(&c.id).copied().unwrap_or_default();
        match groups.iter_mut().find(|(g, _)| *g == c.group) {
            Some(g) => g.1 += v,
            None => groups.push((c.group.clone(), v)),
        }
    }
    let total = groups.iter().map(|g| g.1).sum();
    (groups.into_iter().map(|(g, v)| json!({ "label": g, "amount": eur(v) })).collect(), total)
}

/// Account lines: opening balance, payments and transfers, then the closing line (call or charge, omitted when zero).
fn account(y: &Year, member: &str, last: (NaiveDate, String, Decimal)) -> (Vec<Value>, Decimal, Decimal) {
    let (mut debit, mut credit) = (Decimal::ZERO, Decimal::ZERO);
    let mut rows = vec![];
    let mut push = |d: NaiveDate, label: String, amount: Decimal| {
        // amount: + credits the member, − debits
        if amount < Decimal::ZERO {
            debit -= amount;
        } else {
            credit += amount;
        }
        rows.push(json!({
            "date": date(d), "label": label,
            "debit": if amount < Decimal::ZERO { eur(-amount) } else { String::new() },
            "credit": if amount > Decimal::ZERO { eur(amount) } else { String::new() },
        }));
    };
    let jan1 = NaiveDate::from_ymd_opt(y.year, 1, 1).unwrap();
    let opening = y.opening.members.get(member).copied().unwrap_or_default();
    push(jan1, format!("Solde antérieur au 31/12/{}", y.year - 1), opening);
    for (d, label, amount) in compta::movements(y, member) {
        push(d, label, amount);
    }
    if !last.2.is_zero() {
        push(last.0, last.1, -last.2);
    }
    (rows, debit, credit)
}

fn header(lh: &Letterhead, m: &Member, on: NaiveDate) -> Value {
    json!({
        "assoc": { "name": lh.name, "address": lines(&lh.address) },
        "member": { "name": m.name, "address": lines(&m.address) },
        "place_date": format!("{}, le {}", lh.city, date(on)),
    })
}

/// Data for the call for payment of `member` for year `y`, issued on `on`.
pub fn call_data(assoc: &Association, y: &Year, member: &str, on: NaiveDate) -> Result<Value> {
    let m = assoc.member(member).with_context(|| format!("propriétaire inconnu « {member} »"))?;
    let calls = compta::calls(assoc, y)?;
    let call = calls.iter().find(|c| c.member == member).with_context(|| format!("{member} n'est pas concerné par l'exercice {}", y.year))?;
    // no AG date yet: early call on the draft budget ("anticipation" text when there is one)
    let early = y.ag_date.is_none();
    let variant = if early { Some("anticipation") } else { m.letter.as_deref() };
    let lh = assoc.letterhead();
    let body = variant.and_then(|v| lh.letters.variants.get(v)).unwrap_or(&lh.letters.call);
    let (groups, total) = by_group(assoc, &y.budget);
    let (rows, debit, credit) = account(y, member, (on, format!("Appel de charges {}", y.year), call.share));
    let mut d = header(&lh, m, on);
    let rest = credit - debit;
    d["doc"] = json!({
        "kind": "call",
        "title": if early { format!("APPEL DE CHARGES {} (PAR ANTICIPATION)", y.year) } else { format!("APPEL DE CHARGES {}", y.year) },
        "body": fill(body, y)?,
        "signature": lines(&lh.letters.signature),
        "groups_title": if early { "Répartition des charges (projet de budget)" } else { "Répartition des charges (budget voté)" },
        "groups": groups, "total": eur(total),
        "has_share": !call.permille.is_zero(),
        "permille": format!("{}", call.permille).replace('.', ","), "share": eur(call.share),
        "account_title": format!("Votre compte au {}", date(on)),
        "rows": rows, "debit": eur(debit), "credit": eur(credit),
        "result_label": if rest < Decimal::ZERO { "MONTANT À PAYER" } else { "Solde créditeur, rien à payer" },
        "result": eur(rest.abs()),
        "payment": if rest < Decimal::ZERO { fill(&lh.letters.payment, y)? } else { String::new() },
    });
    Ok(d)
}

/// Data for the account statement of `member` at the end of year `y`.
/// `provisional`: the accounts are not yet approved by the general assembly.
pub fn statement_data(assoc: &Association, y: &Year, member: &str, on: NaiveDate, provisional: bool) -> Result<Value> {
    let m = assoc.member(member).with_context(|| format!("propriétaire inconnu « {member} »"))?;
    let c = compta::close(assoc, y)?;
    // no lot this year (former owner): zero share, only the account is shown
    let permille = compta::shares(assoc)?.get(member).copied().unwrap_or_default();
    let charge = c.charges.get(member).copied().unwrap_or_default();
    let (groups, total) = by_group(assoc, &c.realized);
    let dec31 = NaiveDate::from_ymd_opt(y.year, 12, 31).unwrap();
    let (rows, debit, credit) = account(y, member, (dec31, format!("Votre quote-part exercice {}", y.year), charge));
    let balance = credit - debit;
    debug_assert_eq!(balance, c.balances.get(member).copied().unwrap_or_default());
    let mut d = header(&assoc.letterhead(), m, on);
    d["doc"] = json!({
        "kind": "statement",
        "title": "ARRÊTÉ DES COMPTES",
        "year": y.year,
        "period": format!("du 01/01/{} au 31/12/{}", y.year, y.year),
        "provisional": provisional,
        "groups_title": "Répartition des dépenses réalisées",
        "groups": groups, "total": eur(total),
        "has_share": !permille.is_zero(),
        "permille": format!("{}", permille.round_dp_with_strategy(3, RoundingStrategy::MidpointAwayFromZero)).replace('.', ","),
        "share": eur(charge),
        "account_title": "",
        "rows": rows, "debit": eur(debit), "credit": eur(credit),
        "result_label": if balance < Decimal::ZERO { "Montant restant dû" } else { "Solde créditeur" },
        "result": eur(balance.abs()),
    });
    Ok(d)
}

/// Data for the situation of all owners at the end of year `y`: one document for everyone, before the AG.
pub fn situation_data(assoc: &Association, y: &Year, on: NaiveDate, provisional: bool) -> Result<Value> {
    let c = compta::close(assoc, y)?;
    let money = |v: Decimal| json!({ "text": eur(v), "neg": v < Decimal::ZERO });
    let members = compta::members_of_year(assoc, y)?;
    let bal: Vec<Decimal> = members.iter().map(|m| c.balances.get(m).copied().unwrap_or_default()).collect();
    let rows: Vec<Value> = members
        .iter()
        .zip(&bal)
        .map(|(m, v)| json!({ "name": assoc.member(m).map(|x| x.name.as_str()).unwrap_or(m), "amount": money(*v) }))
        .collect();
    let lh = assoc.letterhead();
    Ok(json!({
        "assoc": { "name": lh.name, "address": lines(&lh.address) },
        "place_date": format!("{}, le {}", lh.city, date(on)),
        "doc": {
            "title": "SITUATION DES PROPRIÉTAIRES",
            "year": y.year,
            "period": format!("du 01/01/{} au 31/12/{}", y.year, y.year),
            "provisional": provisional,
            "column": format!("Situation au 31/12/{}", y.year),
            "rows": rows,
            "total": money(bal.iter().sum()),
            "creditors": money(bal.iter().filter(|v| **v > Decimal::ZERO).sum()),
            "debtors": money(bal.iter().filter(|v| **v < Decimal::ZERO).sum()),
        },
    }))
}

/// The situation PDF of year `y`, written to `out/situation-<annee>.pdf`.
pub fn write_situation(assoc: &Association, y: &Year, on: NaiveDate, provisional: bool, out: &std::path::Path) -> Result<std::path::PathBuf> {
    let pdf = render_with(SITUATION, &[situation_data(assoc, y, on, provisional)?])?.remove(0);
    std::fs::create_dir_all(out)?;
    let f = out.join(format!("situation-{}.pdf", y.year));
    std::fs::write(&f, pdf)?;
    Ok(f)
}

/// Render letters (one `*_data` value each) into PDFs. Fonts are embedded: same output on every computer.
pub fn render(docs: &[Value]) -> Result<Vec<Vec<u8>>> {
    render_with(TEMPLATE, docs)
}

fn render_with(template: &str, docs: &[Value]) -> Result<Vec<Vec<u8>>> {
    let engine = TypstEngine::builder()
        .main_file(format!("{COMMON}\n{template}"))
        .fonts(FONTS)
        .search_fonts_with(TypstKitFontOptions::default().include_system_fonts(false).include_embedded_fonts(true))
        .build();
    docs.iter()
        .map(|d| {
            let mut input = Dict::new();
            input.insert("data".into(), serde_json::to_string(d)?.into_value());
            let doc = engine
                .compile_with_input(input)
                .output
                .map_err(|e| anyhow!("mise en page : {e:?}"))?;
            typst_pdf::pdf(&doc, &Default::default()).map_err(|e| anyhow!("PDF : {e:?}"))
        })
        .collect()
}

/// One letter per member concerned by the year (share or balance), written to `out/<appel|arrete>-<annee>-<id>.pdf`.
/// Kind: "call" or "statement". Returns the files written.
pub fn write_all(
    assoc: &Association,
    y: &Year,
    kind: &str,
    on: NaiveDate,
    provisional: bool,
    out: &std::path::Path,
) -> Result<Vec<std::path::PathBuf>> {
    let members: Vec<String> = compta::members_of_year(assoc, y)?.into_iter().collect();
    let prefix = match kind {
        "call" => "appel",
        "statement" => "arrete",
        _ => bail!("type de courrier inconnu « {kind} »"),
    };
    let docs = members
        .iter()
        .map(|m| if kind == "call" { call_data(assoc, y, m, on) } else { statement_data(assoc, y, m, on, provisional) })
        .collect::<Result<Vec<_>>>()?;
    std::fs::create_dir_all(out)?;
    let mut files = vec![];
    for (m, pdf) in members.iter().zip(render(&docs)?) {
        let f = out.join(format!("{prefix}-{}-{}.pdf", y.year, m.replace(['/', '\\', ' '], "_")));
        std::fs::write(&f, pdf)?;
        files.push(f);
    }
    Ok(files)
}
