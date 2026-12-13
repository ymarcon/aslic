#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Thin layer: each command loads the files, calls aslic-core, returns JSON. No state kept.

use aslic_core::{compta, import, letters, model::*};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

type R = Result<Value, String>;

fn err(e: anyhow::Error) -> String {
    format!("{e:#}")
}

fn load(dir: &str, year: i32) -> Result<(PathBuf, Association, Year), String> {
    let d = PathBuf::from(dir);
    let a = Association::load(&d.join("association.toml")).map_err(err)?;
    let y = Year::load(&d.join(format!("{year}.json"))).map_err(err)?;
    Ok((d, a, y))
}

fn years(dir: &Path) -> Vec<i32> {
    let mut ys: Vec<i32> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".json")?.parse().ok())
        .collect();
    ys.sort();
    ys
}

#[tauri::command]
fn open(dir: String) -> R {
    let d = PathBuf::from(&dir);
    let a = Association::load(&d.join("association.toml")).map_err(err)?;
    Ok(json!({ "name": a.name, "years": years(&d) }))
}

#[tauri::command]
fn summary(dir: String, year: i32) -> R {
    let (_, a, y) = load(&dir, year)?;
    let errors = compta::validate(&a, &y);
    if !errors.is_empty() {
        return Ok(json!({ "year": year, "errors": errors }));
    }
    let c = compta::close(&a, &y).map_err(err)?;
    let paid = compta::payments(&y);
    let calls = compta::calls(&a, &y).map_err(err)?;
    let mut transfers = std::collections::BTreeMap::<&str, Decimal>::new();
    for t in &y.transfers {
        *transfers.entry(&t.from).or_default() -= t.amount;
        *transfers.entry(&t.to).or_default() += t.amount;
    }
    let zero = Decimal::ZERO;

    let members: Vec<Value> = calls
        .iter()
        .map(|call| {
            let m = &call.member;
            json!({
                "id": m,
                "name": a.member(m).map(|x| x.name.as_str()).unwrap_or(m),
                "permille": call.permille,
                "opening": y.opening.members.get(m).unwrap_or(&zero),
                "paid": paid.get(m).unwrap_or(&zero),
                "transfers": transfers.get(m.as_str()).unwrap_or(&zero),
                "call": call.share,
                "due": call.due,
                "charge": c.charges.get(m).unwrap_or(&zero),
                "closing": c.balances.get(m).unwrap_or(&zero),
            })
        })
        .collect();
    let categories: Vec<Value> = a
        .categories
        .iter()
        .map(|cat| {
            json!({
                "group": cat.group, "label": cat.label,
                "budget": y.budget.get(&cat.id).unwrap_or(&zero),
                "realized": c.realized.get(&cat.id).unwrap_or(&zero),
            })
        })
        .collect();
    let mut entries = y.entries.clone();
    entries.sort_by_key(|e| std::cmp::Reverse(e.date));
    let entries: Vec<Value> = entries
        .iter()
        .map(|e| {
            let what = match (&e.member, &e.category, &e.settles) {
                (Some(m), _, _) => a.member(m).map(|x| x.name.clone()).unwrap_or(m.clone()),
                (_, Some(cat), _) => a.category(cat).map(|x| x.label.clone()).unwrap_or(cat.clone()),
                (_, _, Some(p)) => format!("Règlement dette {p}"),
                _ => String::new(),
            };
            json!({ "date": e.date.format("%d/%m/%Y").to_string(), "label": e.label, "amount": e.amount, "what": what })
        })
        .collect();

    Ok(json!({
        "year": year,
        "closed": y.closed,
        "errors": [],
        "bank_opening": y.opening.bank,
        "bank": c.bank,
        "gap_opening": compta::opening_gap(&y),
        "gap": c.gap(),
        "budget_total": y.budget.values().sum::<Decimal>(),
        "realized_total": c.total,
        "members": members,
        "categories": categories,
        "payables": c.open_payables,
        "entries": entries,
    }))
}

#[tauri::command]
fn import_csv(dir: String, year: i32, file: String) -> R {
    let (d, a, mut y) = load(&dir, year)?;
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{file} : {e}"))?;
    let imp = import::parse(&text, &a, &y).map_err(err)?;
    let errors: Vec<String> = imp.errors.iter().map(|(l, m)| format!("ligne {l} : {m}")).collect();
    let (added, payables) = import::merge(&mut y, imp).map_err(err)?;
    y.save(&d.join(format!("{year}.json"))).map_err(err)?;
    Ok(json!({ "added": added, "payables": payables, "errors": errors }))
}

/// One PDF per member in <dir>/courriers/<year>/<appels|arretes>/, then opens that folder.
/// kind: "call" | "statement".
#[tauri::command]
fn letters(dir: String, year: i32, kind: String) -> R {
    let (d, a, y) = load(&dir, year)?;
    let sub = if kind == "call" { "appels" } else { "arretes" };
    let out = d.join("courriers").join(year.to_string()).join(sub);
    let today = chrono::Local::now().date_naive();
    let files = letters::write_all(&a, &y, &kind, today, &out).map_err(err)?;
    let _ = tauri_plugin_opener::open_path(&out, None::<&str>);
    Ok(json!({ "count": files.len(), "folder": out }))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![open, summary, import_csv, letters])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    #[test]
    fn summary_of_real_data() {
        let d = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/asl");
        if !std::path::Path::new(d).join("2025.json").exists() {
            return;
        }
        let s = super::summary(d.into(), 2025).unwrap();
        assert_eq!(s["errors"].as_array().unwrap().len(), 0);
        assert_eq!(s["members"].as_array().unwrap().len(), 17);
        assert_eq!(s["gap"], s["gap_opening"]);
        assert_eq!(super::open(d.into()).unwrap()["years"], serde_json::json!([2025]));
    }
}
