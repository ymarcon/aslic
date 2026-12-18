#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Thin layer: each command loads the files, calls compta-asl-core, returns JSON. No state kept.

use compta_asl_core::{compta, folder::Folder, import, letters};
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

/// Runs an action that changes the folder, so that it can be undone.
fn act(dir: &str, what: String, action: impl FnOnce(&Folder) -> anyhow::Result<()>) -> R {
    folder(dir)?.record(&what, action).map_err(err)?;
    Ok(json!(null))
}

/// Last action that can be undone (null: none).
#[tauri::command]
fn last_action(dir: String) -> R {
    Ok(json!(folder(&dir)?.last_action()))
}

/// Takes back the last action; returns what it was.
#[tauri::command]
fn undo(dir: String) -> R {
    Ok(json!(folder(&dir)?.undo().map_err(err)?))
}

/// "« label » du 10/12/2026" of a bank line sent by the screen.
fn line_name(v: &Option<Value>) -> String {
    v.as_ref().map_or(String::new(), |v| {
        let date = v["date"].as_str().and_then(|d| chrono::NaiveDate::from_str(d).ok()).map(|d| d.format(" du %d/%m/%Y").to_string());
        format!(" « {} »{}", v["label"].as_str().unwrap_or(""), date.unwrap_or_default())
    })
}

/// "ajout", "modification" or "suppression".
fn change(old: bool, new: bool) -> &'static str {
    match (old, new) {
        (false, _) => "ajout",
        (true, true) => "modification",
        (true, false) => "suppression",
    }
}

#[tauri::command]
fn open(dir: String) -> R {
    let f = folder(&dir)?;
    let years = f.years();
    // year to show first: the oldest one still open (else the last)
    let current = years.iter().copied().find(|&y| f.try_year(y).ok().flatten().is_some_and(|y| !y.closed));
    Ok(json!({ "name": f.name().map_err(err)?, "years": years, "current": current.or(years.last().copied()) }))
}

/// Key figures of every year, for the charts of the « Évolution » tab.
/// Each year is read with its own rules; a year whose accounts have errors is left out.
#[tauri::command]
fn evolution(dir: String) -> R {
    let f = folder(&dir)?;
    let winters = f.winters().map_err(err)?;
    let mut years = vec![];
    for year in f.years() {
        let (a, y) = (f.assoc(year).map_err(err)?, f.year(year).map_err(err)?);
        if !compta::validate(&a, &y).is_empty() {
            continue;
        }
        let c = compta::close(&a, &y).map_err(err)?;
        let mut groups: Vec<(String, Decimal)> = vec![];
        for k in &a.categories {
            let v = c.realized.get(&k.id).copied().unwrap_or_default();
            match groups.iter_mut().find(|(g, _)| *g == k.group) {
                Some(g) => g.1 += v,
                None => groups.push((k.group.clone(), v)),
            }
        }
        years.push(json!({
            "year": year,
            "closed": y.closed,
            "budget": y.budget.values().sum::<Decimal>(),
            "realized": c.total,
            "groups": groups.into_iter().map(|(g, v)| json!({ "label": g, "amount": v })).collect::<Vec<_>>(),
            "bank": c.bank,
            "balances": c.balances.values().sum::<Decimal>(),
            "debts": c.open_payables.iter().map(|p| p.amount).sum::<Decimal>(),
            // mean temperature of the winter starting this year, for the chart of `group` (hivers.toml)
            "winter": winters.as_ref().and_then(|w| Some(json!({ "group": w.group, "temperature": w.temperatures.get(&year.to_string())? }))),
        }));
    }
    Ok(json!(years))
}

#[tauri::command]
fn summary(dir: String, year: i32) -> R {
    let f = folder(&dir)?;
    let (a, y) = (&f.assoc(year).map_err(err)?, f.year(year).map_err(err)?);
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
    let history = if y.closed { vec![] } else { f.history(year).map_err(err)? };
    let debt_label = |id: &str| y.opening.payables.iter().find(|p| p.id == id).map(|p| p.label.clone()).unwrap_or(id.to_string());
    let entries: Vec<Value> = order
        .into_iter()
        .map(|i| {
            let e = &y.entries[i];
            let what = match (&e.member, &e.category, e.settles.as_slice()) {
                (Some(m), _, _) => a.member(m).map(|x| x.name.clone()).unwrap_or(m.clone()),
                (_, Some(cat), _) => a.category(cat).map(|x| x.label.clone()).unwrap_or(cat.clone()),
                (_, _, [p]) => format!("Règlement de la dette « {} »", debt_label(p)),
                (_, _, []) => String::new(),
                (_, _, ps) => format!("Règlement des dettes {}", ps.iter().map(|p| format!("« {} »", debt_label(p))).collect::<Vec<_>>().join(", ")),
            };
            json!({ "idx": i, "raw": e, "date": e.date.format("%d/%m/%Y").to_string(), "label": e.label,
                    "amount": e.amount, "what": what, "todo": e.is_unassigned(), "note": e.note,
                    "suggest": if y.closed { None } else { compta_asl_core::suggest::suggest(a, &y, &history, e) } })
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
        // supporting documents, with the bank line each is linked to (idx, or null)
        "statements": f.documents(year, compta_asl_core::folder::RELEVES),
        "documents": f.documents(year, compta_asl_core::folder::JUSTIFICATIFS).into_iter().map(|d| {
            let entry = y.entries.iter().position(|e| e.documents.contains(&d));
            json!({ "name": d, "entry": entry })
        }).collect::<Vec<_>>(),
        "carry": f.carry_differences(year).map_err(err)?,
        "options": options,
    }))
}

#[tauri::command]
fn import_csv(dir: String, year: i32, file: String) -> R {
    let f = folder(&dir)?;
    let mut y = f.year(year).map_err(err)?;
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{file} : {e}"))?;
    let imp = import::parse(&text, &f.assoc(year).map_err(err)?, &y).map_err(err)?;
    let errors: Vec<String> = imp.errors.iter().map(|(l, m)| format!("ligne {l} : {m}")).collect();
    let (added, payables) = import::merge(&mut y, imp).map_err(err)?;
    f.record(&format!("import du relevé dans {year}"), |f| f.save(&y)).map_err(err)?;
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
    let files = letters::write_all(&f.assoc(year).map_err(err)?, &y, &kind, today, provisional, &out).map_err(err)?;
    let _ = tauri_plugin_opener::open_path(&out, None::<&str>);
    Ok(json!({ "count": files.len(), "folder": out }))
}

/// Situation of all owners at year end, one PDF for everyone (sent before the AG).
#[tauri::command]
fn situation(dir: String, year: i32) -> R {
    let f = folder(&dir)?;
    let y = f.year(year).map_err(err)?;
    let today = chrono::Local::now().date_naive();
    let file = letters::write_situation(&f.assoc(year).map_err(err)?, &y, today, f.provisional(year).map_err(err)?, &f.year_dir(year)).map_err(err)?;
    let _ = tauri_plugin_opener::open_path(&file, None::<&str>);
    Ok(json!({ "file": file }))
}

#[tauri::command]
fn close_year(dir: String, year: i32) -> R {
    act(&dir, format!("clôture de {year}"), |f| f.close_year(year))
}

#[tauri::command]
fn reopen_year(dir: String, year: i32) -> R {
    act(&dir, format!("réouverture de {year}"), |f| f.reopen_year(year))
}

#[tauri::command]
fn create_next(dir: String, year: i32) -> R {
    act(&dir, format!("préparation de l'exercice {}", year + 1), |f| f.create_next(year))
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
    act(&dir, format!("budget {year}"), |f| f.set_budget(year, b, ag))
}

fn parse<T: serde::de::DeserializeOwned>(v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("données invalides : {e}"))
}

/// Add (index None), replace or delete (entry None) a bank line.
#[tauri::command]
fn put_entry(dir: String, year: i32, index: Option<usize>, original: Option<Value>, entry: Option<Value>) -> R {
    let what = format!("{} de l'opération{}", change(original.is_some(), entry.is_some()), line_name(if entry.is_some() { &entry } else { &original }));
    let at = match (index, original) {
        (Some(i), Some(o)) => Some((i, parse(o)?)),
        _ => None,
    };
    let new = entry.map(parse).transpose()?;
    act(&dir, what, |f| f.put_entry(year, at, new))
}

/// Copies PDFs or images into <dir>/<year>/<kind>/ (justificatifs or releves); returns their names there.
/// Not undoable (« Annuler » covers the accounts, not files): a document is deleted instead.
#[tauri::command]
fn add_documents(dir: String, year: i32, kind: String, files: Vec<String>) -> R {
    let files: Vec<std::path::PathBuf> = files.into_iter().map(Into::into).collect();
    Ok(json!(folder(&dir)?.add_documents(year, &kind, &files).map_err(err)?))
}

/// Deletes a document no bank line refers to.
#[tauri::command]
fn delete_document(dir: String, year: i32, kind: String, name: String) -> R {
    folder(&dir)?.delete_document(year, &kind, &name).map_err(err)?;
    Ok(json!(null))
}

/// Links a document to a bank line (index + line as last read), or to none (index None).
#[tauri::command]
fn link_document(dir: String, year: i32, name: String, index: Option<usize>, original: Option<Value>) -> R {
    let what = match index {
        Some(_) => format!("rattachement du justificatif « {name} » à l'opération{}", line_name(&original)),
        None => format!("détachement du justificatif « {name} »"),
    };
    let at = match (index, original) {
        (Some(i), Some(o)) => Some((i, parse(o)?)),
        _ => None,
    };
    act(&dir, what, |f| f.link_document(year, &name, at))
}

/// Opens a document in the system viewer.
#[tauri::command]
fn open_document(dir: String, year: i32, kind: String, name: String) -> R {
    let p = folder(&dir)?.document(year, &kind, &name).map_err(err)?;
    tauri_plugin_opener::open_path(&p, None::<&str>).map_err(|e| e.to_string())?;
    Ok(json!(null))
}

/// Add (id None), replace or delete (payable None) a debt of this year.
#[tauri::command]
fn put_payable(dir: String, year: i32, id: Option<String>, payable: Option<Value>) -> R {
    let label = payable.as_ref().and_then(|p| p["label"].as_str()).map(str::to_string).or(id.clone()).unwrap_or_default();
    let what = format!("{} de la dette « {label} » ({year})", change(id.is_some(), payable.is_some()));
    let new = payable.map(parse).transpose()?;
    act(&dir, what, |f| f.put_payable(year, id.as_deref(), new))
}

/// Add or delete (transfer None) a transfer between members.
#[tauri::command]
fn put_transfer(dir: String, year: i32, index: Option<usize>, original: Option<Value>, transfer: Option<Value>) -> R {
    let at = match (index, original) {
        (Some(i), Some(o)) => Some((i, parse(o)?)),
        _ => None,
    };
    let what = format!("{} d'un transfert ({year})", change(at.is_some(), transfer.is_some()));
    let new = transfer.map(parse).transpose()?;
    act(&dir, what, |f| f.put_transfer(year, at, new))
}

/// Year workbook in <dir>/<year>/compta-<year>.xlsx, opened in the spreadsheet app.
#[tauri::command]
fn export_xlsx(dir: String, year: i32) -> R {
    let f = folder(&dir)?;
    let y = f.year(year).map_err(err)?;
    let file = f.year_dir(year).join(format!("compta-{year}.xlsx"));
    compta_asl_core::export::write_xlsx(&f.assoc(year).map_err(err)?, &y, f.provisional(year).map_err(err)?, &file)
        .map_err(|e| format!("{e:#} (si le fichier est ouvert dans un tableur, le fermer puis réessayer)"))?;
    let _ = tauri_plugin_opener::open_path(&file, None::<&str>);
    Ok(json!({ "file": file }))
}

/// One letter for the first member with a share, opened in the PDF viewer.
/// Uses the saved texts: save before previewing.
#[tauri::command]
fn preview_letter(dir: String, year: i32, kind: String) -> R {
    let f = folder(&dir)?;
    let y = f.year(year).map_err(err)?;
    let a = f.assoc(year).map_err(err)?;
    let member = compta::shares(&a).map_err(err)?.into_keys().next().ok_or("aucun propriétaire")?;
    let today = chrono::Local::now().date_naive();
    let data = match kind.as_str() {
        "call" => letters::call_data(&a, &y, &member, today),
        _ => letters::statement_data(&a, &y, &member, today, f.provisional(year).map_err(err)?),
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

/// Rules of one year for the settings screen (read-only once the year is closed).
#[tauri::command]
fn get_assoc(dir: String, year: i32) -> R {
    let f = folder(&dir)?;
    let (a, y) = (f.assoc(year).map_err(err)?, f.year(year).map_err(err)?);
    let variants: Vec<&String> = a.letters.variants.keys().filter(|k| *k != "anticipation").collect();
    // ids used in the year's accounts: they cannot be renamed or removed
    let mut used: std::collections::BTreeSet<&str> = y.opening.members.keys().map(String::as_str).collect();
    used.extend(y.entries.iter().filter_map(|e| e.member.as_deref()));
    used.extend(y.transfers.iter().flat_map(|t| [t.from.as_str(), t.to.as_str()]));
    Ok(json!({ "assoc": a, "year": year, "closed": y.closed, "variants": variants, "used": used,
        "placeholders": compta_asl_core::model::PLACEHOLDERS }))
}

#[tauri::command]
fn save_assoc(dir: String, year: i32, assoc: Value) -> R {
    let a = serde_json::from_value(assoc).map_err(|e| format!("données invalides : {e}"))?;
    act(&dir, format!("règles de l'association {year}"), |f| f.save_assoc(year, a))
}

/// Millièmes of a share table being edited (nothing saved).
#[tauri::command]
fn preview_shares(table: Value) -> R {
    let t: compta_asl_core::model::ShareTable = serde_json::from_value(table).map_err(|e| format!("données invalides : {e}"))?;
    let s = compta::table_shares(&t).map_err(err)?;
    Ok(json!(s.iter().map(|(m, v)| (m.clone(), v.round_dp(3))).collect::<BTreeMap<_, _>>()))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![open, summary, evolution, import_csv, letters, situation, close_year, reopen_year, create_next, set_budget, get_assoc, save_assoc, preview_shares, preview_letter, export_xlsx, put_entry, put_payable, put_transfer, add_documents, delete_document, link_document, open_document, last_action, undo])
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
        let e = super::evolution(d.into()).unwrap();
        let y25 = e.as_array().unwrap().iter().find(|y| y["year"] == 2025).unwrap();
        assert_eq!(y25["realized"], s["realized_total"]);
        assert_eq!(y25["bank"], s["bank"]);
    }

    #[test]
    fn association_round_trip_through_the_screen() {
        let src = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/asl");
        if !std::path::Path::new(src).join("2025/association.toml").exists() {
            return;
        }
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../target/test-app-assoc");
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();
        std::fs::create_dir_all(format!("{dir}/2025")).unwrap();
        for f in ["2025/association.toml", "2025/exercice.json"] {
            std::fs::copy(format!("{src}/{f}"), format!("{dir}/{f}")).unwrap();
        }
        // the copy is edited: open it, whatever the state of the real year
        let p = std::path::PathBuf::from(format!("{dir}/2025/exercice.json"));
        let mut y = compta_asl_core::model::Year::load(&p).unwrap();
        y.closed = false;
        y.save(&p).unwrap();
        let before = super::summary(dir.into(), 2025).unwrap();
        // what the screen receives, edited like the screen does, sent back
        let mut a = super::get_assoc(dir.into(), 2025).unwrap()["assoc"].clone();
        a["members"][0]["address"] = "1 rue Neuve\n00000 Ville".into();
        a["shares"]["segments"][1]["length_m"] = "86.5".into();
        super::save_assoc(dir.into(), 2025, a).unwrap();
        let after = super::summary(dir.into(), 2025).unwrap();
        assert_eq!(before["members"], after["members"], "same figures after a save");
        let pm = super::preview_shares(super::get_assoc(dir.into(), 2025).unwrap()["assoc"]["shares"].clone()).unwrap();
        assert_eq!(pm.as_object().unwrap().len(), 17);

        // letter texts of the year, as the Courriers tab of the Association page edits them
        let mut a = super::get_assoc(dir.into(), 2025).unwrap()["assoc"].clone();
        a["letters"]["signature"] = "Nouveau président".into();
        super::save_assoc(dir.into(), 2025, a.clone()).unwrap();
        assert_eq!(super::get_assoc(dir.into(), 2025).unwrap()["assoc"]["letters"], a["letters"]);
        a["letters"]["call"] = "{inconnu}".into();
        assert!(super::save_assoc(dir.into(), 2025, a).is_err());
    }

    #[test]
    fn bank_line_round_trip_through_the_screen() {
        let src = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/asl");
        if !std::path::Path::new(src).join("2025/association.toml").exists() {
            return;
        }
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../target/test-app-entries");
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();
        std::fs::create_dir_all(format!("{dir}/2025")).unwrap();
        for f in ["2025/association.toml", "2025/exercice.json"] {
            std::fs::copy(format!("{src}/{f}"), format!("{dir}/{f}")).unwrap();
        }
        // the copy is edited: open it, whatever the state of the real year
        let p = std::path::PathBuf::from(format!("{dir}/2025/exercice.json"));
        let mut y = compta_asl_core::model::Year::load(&p).unwrap();
        y.closed = false;
        y.save(&p).unwrap();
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
        // the last two actions are undone in turn: back to one line to assign, then as before
        assert!(super::last_action(dir.into()).unwrap().as_str().unwrap().starts_with("modification de l'opération"));
        super::undo(dir.into()).unwrap();
        assert_eq!(super::summary(dir.into(), 2025).unwrap()["todo"], 1);
        super::undo(dir.into()).unwrap();
        assert_eq!(super::summary(dir.into(), 2025).unwrap()["cards"], s["cards"]);
        // a debt of this year, from the screen
        let p = serde_json::json!({ "id": "", "label": "Neige", "category": s["options"]["categories"][0]["id"], "exercice": 2025, "amount": "3000.00" });
        super::put_payable(dir.into(), 2025, None, Some(p)).unwrap();
        let after = super::summary(dir.into(), 2025).unwrap();
        assert!(after["payables"].as_array().unwrap().iter().any(|p| p["label"] == "Neige" && p["editable"] == true));

        // the budget as the Dépenses tab sends it: French amounts, empty lines
        let mut b: std::collections::BTreeMap<String, String> = s["categories"].as_array().unwrap().iter().map(|c| (c["id"].as_str().unwrap().to_string(), String::new())).collect();
        let first = b.keys().next().unwrap().clone();
        b.insert(first.clone(), "1 234,50".into());
        super::set_budget(dir.into(), 2025, b, Some("2025-04-26".into())).unwrap();
        let cats = super::summary(dir.into(), 2025).unwrap()["categories"].clone();
        let saved: Vec<(String, String)> = cats.as_array().unwrap().iter().map(|c| (c["id"].as_str().unwrap().into(), c["budget"].as_str().unwrap_or("0").into())).filter(|(_, v)| v != "0").collect();
        assert_eq!(saved, vec![(first, "1234.50".to_string())]);
    }
}
