#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Thin layer: each command loads the files, calls aslic-core, returns JSON. No state kept.

use aslic_core::{compta, folder::Folder, import, letters};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::str::FromStr;

type R = Result<Value, String>;

fn err(e: anyhow::Error) -> String {
    format!("{e:#}")
}

fn folder(dir: &str) -> Result<Folder, String> {
    Folder::open(dir).map_err(err)
}

#[tauri::command]
fn open(dir: String) -> R {
    let f = folder(&dir)?;
    let years = f.years();
    // year to show first: the oldest one still open (else the last)
    let current = years.iter().copied().find(|&y| f.try_year(y).ok().flatten().is_some_and(|y| !y.closed));
    Ok(json!({ "name": f.assoc.name, "years": years, "current": current.or(years.last().copied()) }))
}

#[tauri::command]
fn summary(dir: String, year: i32) -> R {
    let f = folder(&dir)?;
    let (a, y) = (&f.assoc, f.year(year).map_err(err)?);
    let errors = compta::validate(a, &y);
    if !errors.is_empty() {
        return Ok(json!({ "year": year, "errors": errors }));
    }
    let c = compta::close(a, &y).map_err(err)?;
    let paid = compta::payments(&y);
    let calls = compta::calls(a, &y).map_err(err)?;
    // previous year, as reference for the budget
    let prev = f.try_year(year - 1).map_err(err)?;
    let prev_realized = prev.as_ref().and_then(|p| compta::close(a, p).ok()).map(|c| c.realized).unwrap_or_default();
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
                "id": cat.id, "group": cat.group, "label": cat.label,
                "budget": y.budget.get(&cat.id).unwrap_or(&zero),
                "realized": c.realized.get(&cat.id).unwrap_or(&zero),
                "prev_budget": prev.as_ref().and_then(|p| p.budget.get(&cat.id)).unwrap_or(&zero),
                "prev_realized": prev_realized.get(&cat.id).unwrap_or(&zero),
            })
        })
        .collect();
    // bank lines, newest first; idx + raw let the screen edit one line safely
    let mut order: Vec<usize> = (0..y.entries.len()).collect();
    order.sort_by_key(|&i| (!y.entries[i].is_unassigned(), std::cmp::Reverse(y.entries[i].date)));
    let debt_label = |id: &str| y.opening.payables.iter().find(|p| p.id == id).map(|p| p.label.clone()).unwrap_or(id.to_string());
    let entries: Vec<Value> = order
        .into_iter()
        .map(|i| {
            let e = &y.entries[i];
            let what = match (&e.member, &e.category, &e.settles) {
                (Some(m), _, _) => a.member(m).map(|x| x.name.clone()).unwrap_or(m.clone()),
                (_, Some(cat), _) => a.category(cat).map(|x| x.label.clone()).unwrap_or(cat.clone()),
                (_, _, Some(p)) => format!("Règlement de la dette « {} »", debt_label(p)),
                _ => String::new(),
            };
            json!({ "idx": i, "raw": e, "date": e.date.format("%d/%m/%Y").to_string(), "label": e.label,
                    "amount": e.amount, "what": what, "todo": e.is_unassigned(), "note": e.note })
        })
        .collect();
    let payables: Vec<Value> = c
        .open_payables
        .iter()
        .map(|p| {
            let mut v = json!(p);
            v["editable"] = json!(y.payables.iter().any(|q| q.id == p.id));
            v["category_label"] = json!(a.category(&p.category).map(|x| x.label.as_str()).unwrap_or(&p.category));
            v
        })
        .collect();
    let transfers: Vec<Value> = y
        .transfers
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let name = |m: &str| a.member(m).map(|x| x.name.clone()).unwrap_or(m.to_string());
            json!({ "idx": i, "raw": t, "date": t.date.format("%d/%m/%Y").to_string(), "label": t.label,
                    "from": name(&t.from), "to": name(&t.to), "amount": t.amount })
        })
        .collect();
    // choices for assigning a bank line
    let options = json!({
        "members": a.members.iter().map(|m| json!({ "id": m.id, "name": m.name })).collect::<Vec<_>>(),
        "categories": a.categories.iter().map(|k| json!({ "id": k.id, "label": k.label })).collect::<Vec<_>>(),
        "debts": y.opening.payables.iter().map(|p| json!({ "id": p.id, "label": p.label, "exercice": p.exercice, "amount": p.amount })).collect::<Vec<_>>(),
    });

    Ok(json!({
        "year": year,
        "closed": y.closed,
        "ag_date": y.ag_date,
        "has_prev": prev.is_some(),
        "prev_closed": prev.as_ref().is_none_or(|p| p.closed),
        "has_next": f.try_year(year + 1).map_err(err)?.is_some(),
        "next_closed": f.try_year(year + 1).map_err(err)?.is_some_and(|n| n.closed),
        "provisional": f.provisional(year).map_err(err)?,
        "letterhead": y.letterhead(a),
        "placeholders": aslic_core::model::PLACEHOLDERS,
        "errors": [],
        "bank_opening": y.opening.bank,
        "bank": c.bank,
        "gap_opening": compta::opening_gap(&y),
        "gap": c.gap(),
        "budget_total": y.budget.values().sum::<Decimal>(),
        "realized_total": c.total,
        "members": members,
        "categories": categories,
        "payables": payables,
        "entries": entries,
        "transfers": transfers,
        "todo": y.entries.iter().filter(|e| e.is_unassigned()).count(),
        "options": options,
    }))
}

#[tauri::command]
fn import_csv(dir: String, year: i32, file: String) -> R {
    let f = folder(&dir)?;
    let mut y = f.year(year).map_err(err)?;
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{file} : {e}"))?;
    let imp = import::parse(&text, &f.assoc, &y).map_err(err)?;
    let errors: Vec<String> = imp.errors.iter().map(|(l, m)| format!("ligne {l} : {m}")).collect();
    let (added, payables) = import::merge(&mut y, imp).map_err(err)?;
    f.save(&y).map_err(err)?;
    Ok(json!({ "added": added, "payables": payables, "errors": errors }))
}

/// One PDF per member in <dir>/<year>/<appels|arretes>/, then opens that folder.
/// kind: "call" | "statement".
#[tauri::command]
fn letters(dir: String, year: i32, kind: String) -> R {
    let f = folder(&dir)?;
    let y = f.year(year).map_err(err)?;
    let sub = if kind == "call" { "appels" } else { "arretes" };
    let out = f.year_dir(year).join(sub);
    let today = chrono::Local::now().date_naive();
    let provisional = f.provisional(year).map_err(err)?;
    let files = letters::write_all(&f.assoc, &y, &kind, today, provisional, &out).map_err(err)?;
    let _ = tauri_plugin_opener::open_path(&out, None::<&str>);
    Ok(json!({ "count": files.len(), "folder": out }))
}

#[tauri::command]
fn close_year(dir: String, year: i32) -> R {
    folder(&dir)?.close_year(year).map_err(err)?;
    Ok(json!(null))
}

#[tauri::command]
fn reopen_year(dir: String, year: i32) -> R {
    folder(&dir)?.reopen_year(year).map_err(err)?;
    Ok(json!(null))
}

#[tauri::command]
fn create_next(dir: String, year: i32) -> R {
    folder(&dir)?.create_next(year).map_err(err)?;
    Ok(json!(null))
}

/// budget: category id → amount as typed ("1 500,00" accepted); ag_date: "YYYY-MM-DD" or empty.
#[tauri::command]
fn set_budget(dir: String, year: i32, budget: BTreeMap<String, String>, ag_date: Option<String>) -> R {
    let mut b = BTreeMap::new();
    for (k, v) in budget {
        let amount = import::parse_amount(&v).map_err(err)?.unwrap_or_default();
        b.insert(k, amount);
    }
    let ag = match ag_date.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(s) => Some(chrono::NaiveDate::from_str(s).map_err(|_| format!("date d'AG invalide « {s} »"))?),
    };
    folder(&dir)?.set_budget(year, b, ag).map_err(err)?;
    Ok(json!(null))
}

fn parse<T: serde::de::DeserializeOwned>(v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("données invalides : {e}"))
}

/// Add (index None), replace or delete (entry None) a bank line.
#[tauri::command]
fn put_entry(dir: String, year: i32, index: Option<usize>, original: Option<Value>, entry: Option<Value>) -> R {
    let at = match (index, original) {
        (Some(i), Some(o)) => Some((i, parse(o)?)),
        _ => None,
    };
    let new = entry.map(parse).transpose()?;
    folder(&dir)?.put_entry(year, at, new).map_err(err)?;
    Ok(json!(null))
}

/// Add (id None), replace or delete (payable None) a debt of this year.
#[tauri::command]
fn put_payable(dir: String, year: i32, id: Option<String>, payable: Option<Value>) -> R {
    let new = payable.map(parse).transpose()?;
    folder(&dir)?.put_payable(year, id.as_deref(), new).map_err(err)?;
    Ok(json!(null))
}

/// Add or delete (transfer None) a transfer between members.
#[tauri::command]
fn put_transfer(dir: String, year: i32, index: Option<usize>, original: Option<Value>, transfer: Option<Value>) -> R {
    let at = match (index, original) {
        (Some(i), Some(o)) => Some((i, parse(o)?)),
        _ => None,
    };
    let new = transfer.map(parse).transpose()?;
    folder(&dir)?.put_transfer(year, at, new).map_err(err)?;
    Ok(json!(null))
}

/// Year workbook in <dir>/<year>/compta-<year>.xlsx, opened in the spreadsheet app.
#[tauri::command]
fn export_xlsx(dir: String, year: i32) -> R {
    let f = folder(&dir)?;
    let y = f.year(year).map_err(err)?;
    let file = f.year_dir(year).join(format!("compta-{year}.xlsx"));
    aslic_core::export::write_xlsx(&f.assoc, &y, f.provisional(year).map_err(err)?, &file)
        .map_err(|e| format!("{e:#} (si le fichier est ouvert dans un tableur, le fermer puis réessayer)"))?;
    let _ = tauri_plugin_opener::open_path(&file, None::<&str>);
    Ok(json!({ "file": file }))
}

/// Association details and letter texts of one year.
#[tauri::command]
fn set_letterhead(dir: String, year: i32, letterhead: Value) -> R {
    let lh = serde_json::from_value(letterhead).map_err(|e| format!("données invalides : {e}"))?;
    folder(&dir)?.set_letterhead(year, lh).map_err(err)?;
    Ok(json!(null))
}

/// One letter for the first member with a share, opened in the PDF viewer.
/// Uses the saved texts: save before previewing.
#[tauri::command]
fn preview_letter(dir: String, year: i32, kind: String) -> R {
    let f = folder(&dir)?;
    let y = f.year(year).map_err(err)?;
    let member = compta::shares(&f.assoc, year).map_err(err)?.into_keys().next().ok_or("aucun propriétaire")?;
    let today = chrono::Local::now().date_naive();
    let data = match kind.as_str() {
        "call" => letters::call_data(&f.assoc, &y, &member, today),
        _ => letters::statement_data(&f.assoc, &y, &member, today, f.provisional(year).map_err(err)?),
    }
    .map_err(err)?;
    let pdf = letters::render(&[data]).map_err(err)?.remove(0);
    let out = f.year_dir(year);
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let file = out.join(format!("apercu-{}.pdf", if kind == "call" { "appel" } else { "arrete" }));
    std::fs::write(&file, pdf).map_err(|e| e.to_string())?;
    let _ = tauri_plugin_opener::open_path(&file, None::<&str>);
    Ok(json!({ "file": file }))
}

/// Association rules for the settings screen, with how each share table is used.
#[tauri::command]
fn get_assoc(dir: String) -> R {
    let f = folder(&dir)?;
    let tables: Vec<Value> = f
        .assoc
        .share_tables
        .iter()
        .map(|t| {
            let (years, locked) = f.table_use(t.from_year);
            json!({ "from_year": t.from_year, "years": years, "locked": locked })
        })
        .collect();
    let variants: Vec<&String> = f.assoc.letters.variants.keys().filter(|k| *k != "anticipation").collect();
    Ok(json!({ "assoc": f.assoc, "tables": tables, "first_open_year": f.first_open_year(), "variants": variants }))
}

#[tauri::command]
fn save_assoc(dir: String, assoc: Value) -> R {
    let a = serde_json::from_value(assoc).map_err(|e| format!("données invalides : {e}"))?;
    folder(&dir)?.save_assoc(a).map_err(err)?;
    Ok(json!(null))
}

/// Millièmes of a share table being edited (nothing saved).
#[tauri::command]
fn preview_shares(table: Value) -> R {
    let t: aslic_core::model::ShareTable = serde_json::from_value(table).map_err(|e| format!("données invalides : {e}"))?;
    let s = compta::table_shares(&t).map_err(err)?;
    Ok(json!(s.iter().map(|(m, v)| (m.clone(), v.round_dp(3))).collect::<BTreeMap<_, _>>()))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![open, summary, import_csv, letters, close_year, reopen_year, create_next, set_budget, get_assoc, save_assoc, preview_shares, set_letterhead, preview_letter, export_xlsx, put_entry, put_payable, put_transfer])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    #[test]
    fn summary_of_real_data() {
        let d = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/asl");
        if !std::path::Path::new(d).join("2025/exercice.json").exists() {
            return;
        }
        let s = super::summary(d.into(), 2025).unwrap();
        assert_eq!(s["errors"].as_array().unwrap().len(), 0);
        assert_eq!(s["members"].as_array().unwrap().len(), 17);
        assert_eq!(s["gap"], s["gap_opening"]);
        assert!(super::open(d.into()).unwrap()["years"].as_array().unwrap().contains(&2025.into()));
    }

    #[test]
    fn association_round_trip_through_the_screen() {
        let src = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/asl");
        if !std::path::Path::new(src).join("association.toml").exists() {
            return;
        }
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../target/test-app-assoc");
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();
        // copied in the earlier layout (2025.json at the top): opening migrates it
        std::fs::copy(format!("{src}/association.toml"), format!("{dir}/association.toml")).unwrap();
        std::fs::copy(format!("{src}/2025/exercice.json"), format!("{dir}/2025.json")).unwrap();
        let before = super::summary(dir.into(), 2025).unwrap();
        // what the screen receives, edited like the screen does, sent back
        let mut a = super::get_assoc(dir.into()).unwrap()["assoc"].clone();
        a["members"][0]["address"] = "1 rue Neuve\n00000 Ville".into();
        a["share_tables"][0]["segments"][1]["length_m"] = "86.5".into();
        super::save_assoc(dir.into(), a).unwrap();
        let after = super::summary(dir.into(), 2025).unwrap();
        assert_eq!(before["members"], after["members"], "same figures after a save");
        let pm = super::preview_shares(super::get_assoc(dir.into()).unwrap()["assoc"]["share_tables"][0].clone()).unwrap();
        assert_eq!(pm.as_object().unwrap().len(), 17);

        // letter texts of the year, as the Courriers tab edits them
        let mut lh = super::summary(dir.into(), 2025).unwrap()["letterhead"].clone();
        lh["letters"]["signature"] = "Nouveau président".into();
        super::set_letterhead(dir.into(), 2025, lh.clone()).unwrap();
        assert_eq!(super::summary(dir.into(), 2025).unwrap()["letterhead"], lh);
        lh["letters"]["call"] = "{inconnu}".into();
        assert!(super::set_letterhead(dir.into(), 2025, lh).is_err());
    }

    #[test]
    fn bank_line_round_trip_through_the_screen() {
        let src = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/asl");
        if !std::path::Path::new(src).join("association.toml").exists() {
            return;
        }
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../target/test-app-entries");
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();
        // copied in the earlier layout (2025.json at the top): opening migrates it
        std::fs::copy(format!("{src}/association.toml"), format!("{dir}/association.toml")).unwrap();
        std::fs::copy(format!("{src}/2025/exercice.json"), format!("{dir}/2025.json")).unwrap();
        let s = super::summary(dir.into(), 2025).unwrap();
        let line = &s["entries"][0];
        let (idx, raw) = (line["idx"].as_u64().map(|i| i as usize), line["raw"].clone());
        // unassign it (as the screen sends it), then the year shows one line to assign
        let mut e = raw.clone();
        for k in ["member", "category", "settles"] {
            e.as_object_mut().unwrap().remove(k);
        }
        super::put_entry(dir.into(), 2025, idx, Some(raw.clone()), Some(e.clone())).unwrap();
        assert_eq!(super::summary(dir.into(), 2025).unwrap()["todo"], 1);
        // the old screen copy is now stale
        assert!(super::put_entry(dir.into(), 2025, idx, Some(raw.clone()), None).is_err());
        // put it back: the year is as before
        super::put_entry(dir.into(), 2025, idx, Some(e), Some(raw)).unwrap();
        assert_eq!(super::summary(dir.into(), 2025).unwrap()["cards"], s["cards"]);
        // a debt of this year, from the screen
        let p = serde_json::json!({ "id": "", "label": "Neige", "category": s["options"]["categories"][0]["id"], "exercice": 2025, "amount": "3000.00" });
        super::put_payable(dir.into(), 2025, None, Some(p)).unwrap();
        let after = super::summary(dir.into(), 2025).unwrap();
        assert!(after["payables"].as_array().unwrap().iter().any(|p| p["label"] == "Neige" && p["editable"] == true));
    }
}
