use crate::compta::*;
use crate::import;
use crate::model::*;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::str::FromStr;

#[test]
fn allocate_adds_up_to_the_cent() {
    let w: BTreeMap<_, _> = [("a", 1), ("b", 1), ("c", 1)].map(|(k, v)| (k.to_string(), Decimal::from(v))).into();
    let a = allocate(dec!(100), &w);
    assert_eq!(a.values().sum::<Decimal>(), dec!(100));
    assert_eq!(a["a"], dec!(33.34)); // leftover cent goes to the first on ties
    assert_eq!(a["b"], dec!(33.33));
}

/// Two lots on one segment; lot 2 sold by S (seller) to B (buyer): from 2026 the table says B.
/// Earlier format (one file, tables by starting year): folder tests start from it, so they also
/// check the split into year folders.
const SMALL: &str = r#"
name = "ASL test"
address = "1 chemin"
city = "Ville"
[[share_tables]]
from_year = 2025
segments = [{ id = "A", label = "Chemin", length_m = "100" }]
lots = [{ member = "K", dwellings = 1, segments = ["A"] }, { member = "S", dwellings = 1, segments = ["A"] }]
[[share_tables]]
from_year = 2026
segments = [{ id = "A", label = "Chemin", length_m = "100" }]
lots = [{ member = "K", dwellings = 1, segments = ["A"] }, { member = "B", dwellings = 1, segments = ["A"] }]
[[members]]
id = "K"
name = "Keeper"
address = "x"
[[members]]
id = "S"
name = "Seller"
address = "x"
[[members]]
id = "B"
name = "Buyer"
address = "x"
[[categories]]
id = "route"
label = "Route"
group = "Entretien"
[letters]
call = "Madame, Monsieur, appel {annee}."
payment = "Virement"
signature = "Le président"
"#;

/// Rules of one year of SMALL.
fn small(year: i32) -> Association {
    toml::from_str::<Legacy>(SMALL).unwrap().for_year(year, None).unwrap()
}

fn small_2026() -> (Association, Year) {
    let a = small(2026);
    let y: Year = serde_json::from_value(serde_json::json!({
        "year": 2026,
        "opening": { "bank": "50", "members": { "K": "0", "S": "-30", "B": "0" } },
        "budget": { "route": "1000" },
    }))
    .unwrap();
    (a, y)
}

#[test]
fn sale_former_owner_and_transfer() {
    let (a, mut y) = small_2026();
    // the 2025 owner is charged for 2025, the buyer from 2026
    assert!(shares(&small(2025)).unwrap().contains_key("S"));
    assert!(!shares(&a).unwrap().contains_key("S"));

    // former owner S still owes 30: listed, nothing to pay as a share, debt called
    let c = calls(&a, &y).unwrap();
    let s = c.iter().find(|c| c.member == "S").expect("former owner with a debt must be listed");
    assert_eq!((s.permille, s.share, s.due), (Decimal::ZERO, Decimal::ZERO, dec!(30)));
    assert_eq!(c.iter().find(|c| c.member == "B").unwrap().due, dec!(500));

    // the notaire has the buyer take over the seller's debt: transfer 30 from B to S
    let gap = opening_gap(&y);
    y.transfers.push(Transfer {
        date: chrono::NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(),
        label: "Reprise du solde vendeur".into(),
        from: "B".into(),
        to: "S".into(),
        amount: dec!(30),
    });
    assert!(validate(&a, &y).is_empty());
    let cl = close(&a, &y).unwrap();
    assert_eq!(cl.balances["S"], Decimal::ZERO);
    assert_eq!(cl.balances["B"], dec!(-30)); // no expense entered yet: only the transfer
    assert_eq!(cl.gap(), gap, "a transfer never moves money in the bank");
    // S still gets a statement for 2026 (the transfer is on it)
    assert!(members_of_year(&a, &y).unwrap().contains("S"));
    let st = crate::letters::statement_data(&a, &y, "S", y.transfers[0].date, true).unwrap();
    assert_eq!(st["doc"]["has_share"], false);
    assert_eq!(st["doc"]["rows"].as_array().unwrap().len(), 2, "opening + transfer, no zero charge line");

    y.transfers[0].to = "B".into();
    assert!(!validate(&a, &y).is_empty(), "transfer to oneself is refused");
}

#[test]
fn amounts_and_dates_in_french() {
    assert_eq!(import::parse_amount("1 386,53 €").unwrap(), Some(dec!(1386.53)));
    assert_eq!(import::parse_amount("1.386,53").unwrap(), Some(dec!(1386.53)));
    assert_eq!(import::parse_amount("84.08").unwrap(), Some(dec!(84.08)));
    assert_eq!(import::parse_amount(" ").unwrap(), None);
    assert!(import::parse_date("22/12/2025").is_some());
    assert!(import::parse_date("????").is_none());
}

// ---- against the real 2025 workbook (data/ is not committed: these tests skip without it)

fn data() -> Option<PathBuf> {
    let d = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data/asl");
    d.join("2025/association.toml").exists().then_some(d)
}

/// Test reference files (sheet results, CSV export), kept out of the association folder.
fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data/fixtures").join(name)
}

fn expected(_d: &std::path::Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(fixture("expected-2025.json")).unwrap()).unwrap()
}

fn money(v: &serde_json::Value) -> Decimal {
    Decimal::from_str(v.as_str().unwrap()).unwrap()
}

#[test]
fn shares_match_the_sheet() {
    let Some(d) = data() else { return };
    let a = Association::load(&d.join("2025/association.toml")).unwrap();
    let s = shares(&a).unwrap();
    assert_eq!(s.values().sum::<Decimal>().round_dp(9), dec!(1000));
    for (m, v) in expected(&d)["shares"].as_object().unwrap() {
        let want = Decimal::from_str(v.as_str().unwrap()).unwrap();
        assert!((s[m] - want).abs() < dec!(0.000001), "{m}: {} vs {want}", s[m]);
    }
}

#[test]
fn closing_2025_matches_the_sheet() {
    let Some(d) = data() else { return };
    let a = Association::load(&d.join("2025/association.toml")).unwrap();
    let y = Year::load(&d.join("2025/exercice.json")).unwrap();
    let exp = expected(&d);
    let c = close(&a, &y).unwrap();

    assert_eq!(c.total, money(&exp["realized"]));
    assert_eq!(c.charges.values().sum::<Decimal>(), c.total);
    for (m, v) in exp["balances"].as_object().unwrap() {
        // the sheet rounds each member separately; we split exactly: at most 1 cent apart
        assert!((c.balances[m] - money(v)).abs() <= dec!(0.01), "{m}: {} vs {}", c.balances[m], money(v));
    }
    assert_eq!(c.open_payables.iter().map(|p| p.amount).sum::<Decimal>(), dec!(10500));
    assert_eq!(c.gap(), opening_gap(&y), "bank − balances − debts must not move");
    println!("bank computed {} / sheet {}", c.bank, money(&exp["bank"]));
}

#[test]
fn call_2025_is_budget_share_minus_credit() {
    let Some(d) = data() else { return };
    let a = Association::load(&d.join("2025/association.toml")).unwrap();
    let y = Year::load(&d.join("2025/exercice.json")).unwrap();
    let calls = calls(&a, &Year { entries: vec![], ..y.clone() }).unwrap();
    for c in &calls {
        assert_eq!(c.due, (c.share - c.balance).max(Decimal::ZERO), "{}", c.member);
    }
    // a member with 1 dwelling on segments A+C: 227.09 share − 143.01 credit = 84.08, as paid in the sheet
    assert!(calls.iter().any(|c| (c.share, c.balance, c.due) == (dec!(227.09), dec!(143.01), dec!(84.08))));
    assert_eq!(calls.iter().map(|c| c.share).sum::<Decimal>(), dec!(10000));
}

#[test]
fn csv_import_rebuilds_the_year() {
    let Some(d) = data() else { return };
    let a = Association::load(&d.join("2025/association.toml")).unwrap();
    let y = Year::load(&d.join("2025/exercice.json")).unwrap();
    let mut empty = Year { entries: vec![], payables: vec![], closed: false, ..y.clone() };
    let imp = import::parse(&std::fs::read_to_string(fixture("compta-2025.csv")).unwrap(), &a, &empty).unwrap();

    // one cheque in the sheet has no owner in column A: kept "à affecter", not guessed, not lost
    assert!(imp.errors.is_empty(), "{:?}", imp.errors);
    let todo: Vec<&Entry> = imp.entries.iter().filter(|e| e.is_unassigned()).collect();
    assert_eq!(todo.len(), 1);
    assert_eq!(todo[0].note.as_deref(), Some("propriétaire non indiqué"));
    let (ne, np) = import::merge(&mut empty, imp).unwrap();
    assert_eq!((ne, np), (y.entries.len(), 1));
    // the year still computes (the line is in the bank only), the check shows the gap
    let c = close(&a, &empty).unwrap();
    assert_ne!(c.gap(), opening_gap(&empty));
    // importing the same file twice adds nothing
    let again = import::parse(&std::fs::read_to_string(fixture("compta-2025.csv")).unwrap(), &a, &empty).unwrap();
    assert_eq!(import::merge(&mut empty, again).unwrap(), (0, 0));
    for e in empty.entries.iter().filter(|e| !e.is_unassigned()) {
        assert!(y.entries.contains(e), "unexpected {e:?}");
    }
}

#[test]
fn eur_in_french() {
    use crate::letters::eur;
    assert_eq!(eur(dec!(1062.476)), "1\u{202F}062,48\u{A0}€");
    assert_eq!(eur(dec!(-84.08)), "−84,08\u{A0}€");
    assert_eq!(eur(dec!(0)), "0,00\u{A0}€");
}

#[test]
fn letters_match_the_sheet_and_render() {
    use crate::letters::*;
    let Some(d) = data() else { return };
    let a = Association::load(&d.join("2025/association.toml")).unwrap();
    let y = Year::load(&d.join("2025/exercice.json")).unwrap();
    let on = chrono::NaiveDate::from_ymd_opt(2025, 5, 1).unwrap();
    let exp = expected(&d);

    // call as sent before any 2025 payment: 2 dwellings on A+B, 1062.48 − 669.14 credit = 393.34 (sheet "Appel")
    let before = Year { entries: vec![], ..y.clone() };
    let docs: Vec<_> = a.members.iter().map(|m| call_data(&a, &before, &m.id, on).unwrap()).collect();
    assert!(docs.iter().any(|c| c["doc"]["result"] == "393,34\u{A0}€" && c["doc"]["share"] == "1\u{202F}062,48\u{A0}€"));
    assert!(docs.iter().all(|c| !c["doc"]["body"].as_str().unwrap().contains('{')), "placeholder left");

    // statement: final line = sheet balance (± 1 cent)
    for m in &a.members {
        let s = statement_data(&a, &y, &m.id, on, true).unwrap();
        let shown = s["doc"]["result"].as_str().unwrap().replace(['\u{202F}', '\u{A0}', '€'], "").replace(',', ".");
        let want = money(&exp["balances"][&m.id]).abs();
        assert!((Decimal::from_str(&shown).unwrap() - want).abs() <= dec!(0.01), "{}: {shown} vs {want}", m.id);
    }

    // render one of each, kept in target/ for a visual check
    let pdfs = render(&[docs[0].clone(), statement_data(&a, &y, &a.members[0].id, on, true).unwrap()]).unwrap();
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/letters-sample");
    std::fs::create_dir_all(&out).unwrap();
    for (i, pdf) in pdfs.iter().enumerate() {
        assert!(pdf.starts_with(b"%PDF"));
        std::fs::write(out.join(format!("{i}.pdf")), pdf).unwrap();
    }
    let files = write_all(&a, &y, "statement", on, true, &out).unwrap();
    assert_eq!(files.len(), a.members.len());
    assert!(write_all(&a, &y, "autre", on, true, &out).is_err());
}

#[test]
fn year_cycle_close_reopen_and_next_budget() {
    use crate::folder::Folder;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-folder");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("association.toml"), SMALL).unwrap();
    let d = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
    let y2025: Year = serde_json::from_value(serde_json::json!({
        "year": 2025, "ag_date": "2025-04-26",
        "opening": { "bank": "100", "members": { "K": "100" } },
        "budget": { "route": "1000" },
        "entries": [{ "date": "2025-03-01", "label": "VIR K", "amount": "400", "member": "K" }],
    }))
    .unwrap();
    y2025.save(&dir.join("2025.json")).unwrap();
    let f = Folder::open(&dir).unwrap();

    // winter temperatures: optional file at the root
    assert_eq!(f.winters().unwrap(), None);
    std::fs::write(dir.join("hivers.toml"), "group = \"Route\"\n[temperatures]\n2025 = -0.5\n").unwrap();
    assert_eq!(f.winters().unwrap().unwrap().temperatures["2025"], -0.5);

    // prepare 2026 before closing 2025: opening follows 2025
    f.create_next(2025).unwrap();
    assert_eq!(f.years(), vec![2025, 2026]);
    assert_eq!(f.year(2026).unwrap().opening.bank, dec!(500));
    let mut y = f.year(2025).unwrap();
    y.entries.push(Entry { date: d("2025-06-01"), label: "Goudron".into(), amount: dec!(-200), member: None, category: Some("route".into()), settles: vec![], note: None, documents: vec![] });
    f.save(&y).unwrap();
    let o = f.year(2026).unwrap().opening;
    assert_eq!((o.bank, o.members["K"], o.members["S"]), (dec!(300), dec!(400), dec!(-100)), "2026 opening refreshed");

    // draft budget 2026: early call, provisional 2025 statements
    f.set_budget(2026, [("route".to_string(), dec!(600))].into(), None).unwrap();
    let early = crate::letters::call_data(&f.assoc(2026).unwrap(), &f.year(2026).unwrap(), "K", d("2025-12-15")).unwrap();
    assert!(early["doc"]["title"].as_str().unwrap().contains("ANTICIPATION"));
    assert!(f.provisional(2025).unwrap());

    // closing order
    assert!(f.close_year(2026).unwrap_err().to_string().contains("2025"));
    f.close_year(2025).unwrap();
    assert!(f.year(2025).unwrap().closed);
    assert!(f.save(&f.year(2025).unwrap()).is_err(), "closed year is locked");
    assert!(f.set_budget(2025, BTreeMap::new(), None).is_err());

    // AG of 2026 votes the budget and approves 2025
    f.set_budget(2026, [("route".to_string(), dec!(800)), ("route".to_string(), dec!(0))].into(), Some(d("2026-04-25"))).unwrap();
    assert!(f.year(2026).unwrap().budget.is_empty(), "zero lines dropped");
    f.set_budget(2026, [("route".to_string(), dec!(800))].into(), Some(d("2026-04-25"))).unwrap();
    assert!(!f.provisional(2025).unwrap());
    assert!(f.set_budget(2026, [("route".to_string(), dec!(-1))].into(), None).is_err());

    // reopen in reverse order; closing creates the next year
    f.close_year(2026).unwrap();
    assert_eq!(f.years(), vec![2025, 2026, 2027]);
    assert!(f.reopen_year(2025).is_err());
    f.reopen_year(2026).unwrap();
    f.reopen_year(2025).unwrap();
    assert!(!f.year(2025).unwrap().closed);
}

#[test]
fn rules_are_kept_per_year() {
    use crate::folder::Folder;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-assoc");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // earlier layout: common association.toml (two tables, 2025 and 2026) + 2025.json with its own letterhead
    std::fs::write(dir.join("association.toml"), SMALL).unwrap();
    let mut lh = small(2025).letterhead();
    lh.letters.signature = "Le président 2025".into();
    let y2025 = serde_json::json!({
        "year": 2025, "ag_date": "2025-04-26",
        "opening": { "bank": "100", "members": { "K": "100" } },
        "entries": [{ "date": "2025-03-01", "label": "Goudron", "amount": "-100", "category": "route" }],
        "letterhead": lh,
    });
    std::fs::write(dir.join("2025.json"), y2025.to_string()).unwrap();
    let f = Folder::open(&dir).unwrap();

    // split: the 2025 rules carry the 2025 table and the year's own texts; the old file is kept aside
    assert!(dir.join("association.toml.ancien").exists() && !dir.join("association.toml").exists());
    let a25 = f.assoc(2025).unwrap();
    assert_eq!(a25.shares, small(2025).shares);
    assert_eq!(a25.letters.signature, "Le président 2025");
    assert!(!std::fs::read_to_string(dir.join("2025/exercice.json")).unwrap().contains("letterhead"));
    assert!(Folder::open(&dir).is_ok(), "opening again changes nothing");

    // the next year starts with a copy, then lives its own life
    f.close_year(2025).unwrap(); // creates 2026
    assert_eq!(f.assoc(2026).unwrap(), a25);
    let mut a26 = a25.clone();
    a26.shares = small(2026).shares; // S sold to B
    a26.members[0].name = "Nouveau nom".into();
    a26.members[0].address = "2 rue\n74400 Ville".into();
    a26.letters.signature = "La nouvelle présidente".into();
    f.save_assoc(2026, a26.clone()).unwrap();
    assert_eq!(f.assoc(2026).unwrap(), a26);
    assert_eq!(f.assoc(2025).unwrap(), a25, "a closed year's rules never change");
    let on = chrono::NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
    let sig = |y: i32| crate::letters::call_data(&f.assoc(y).unwrap(), &f.year(y).unwrap(), "K", on).unwrap()["doc"]["signature"].clone();
    assert_eq!((sig(2025), sig(2026)), (serde_json::json!(["Le président 2025"]), serde_json::json!(["La nouvelle présidente"])));

    // closed year: refused, whatever the change
    assert!(f.save_assoc(2025, a26.clone()).unwrap_err().to_string().contains("clôturé"));

    // a member used in the year's accounts cannot be removed; an unused one can
    let mut c = a26.clone();
    c.members.retain(|m| m.id != "S"); // S has a balance carried into 2026
    assert!(f.save_assoc(2026, c).unwrap_err().to_string().contains("« S »"));
    let mut c = a26.clone();
    c.members.push(Member { id: "N".into(), name: "Nouveau".into(), address: String::new(), letter: None });
    f.save_assoc(2026, c.clone()).unwrap();
    c.members.retain(|m| m.id != "N");
    f.save_assoc(2026, c).unwrap();

    // the year's key changes the following openings: 2027 created, then 2026 key edited
    f.create_next(2026).unwrap();
    let mut y = f.year(2026).unwrap();
    y.entries.push(Entry { date: on, label: "Goudron".into(), amount: dec!(-100), member: None, category: Some("route".into()), settles: vec![], note: None, documents: vec![] });
    f.save(&y).unwrap();
    assert_eq!(f.year(2027).unwrap().opening.members["B"], dec!(-50));
    let mut c = f.assoc(2026).unwrap();
    c.shares.lots[1].dwellings = 3; // B's lot: 3 dwellings of 4 on the segment
    f.save_assoc(2026, c).unwrap();
    assert_eq!(f.year(2027).unwrap().opening.members["B"], dec!(-75));

    // a member carried into a year whose rules do not know them is added there
    let mut a27 = f.assoc(2027).unwrap();
    a27.members.retain(|m| m.id != "S");
    a27.shares = f.assoc(2026).unwrap().shares;
    std::fs::write(dir.join("2027/association.toml"), toml::to_string(&a27).unwrap()).unwrap();
    let mut y = f.year(2026).unwrap();
    y.entries.push(Entry { date: on, label: "VIR S".into(), amount: dec!(10), member: Some("S".into()), category: None, settles: vec![], note: None, documents: vec![] });
    f.save(&y).unwrap();
    assert!(f.assoc(2027).unwrap().member("S").is_some());

    // letter texts: unknown placeholder, empty mandatory text
    let mut bad = f.assoc(2026).unwrap();
    bad.letters.call = "Appel {anne}".into();
    bad.letters.signature = " ".into();
    let e = f.save_assoc(2026, bad).unwrap_err().to_string();
    assert!(e.contains("{anne}") && e.contains("signature"), "{e}");

    // rule checks
    let mut c = a26.clone();
    c.members.push(c.members[0].clone());
    c.shares.lots[0].segments = vec!["Z".into()];
    let errs = c.validate().join("\n");
    assert!(errs.contains("en double") && errs.contains("« Z » inconnu"), "{errs}");
}

#[test]
fn xlsx_export_writes_every_sheet() {
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/export-sample");
    // small case with a transfer: the Transferts sheet appears
    let (a, mut y) = small_2026();
    y.transfers.push(Transfer {
        date: chrono::NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(),
        label: "Reprise du solde vendeur".into(),
        from: "B".into(),
        to: "S".into(),
        amount: dec!(30),
    });
    let f = out.join("small-2026.xlsx");
    crate::export::write_xlsx(&a, &y, true, &f).unwrap();
    let bytes = std::fs::read(&f).unwrap();
    assert!(bytes.starts_with(b"PK"), "xlsx is a zip");
    // invalid year: refused, nothing half-written
    y.transfers[0].to = "B".into();
    assert!(crate::export::write_xlsx(&a, &y, true, &out.join("bad.xlsx")).is_err());
    assert!(!out.join("bad.xlsx").exists());

    let Some(d) = data() else { return };
    let a = Association::load(&d.join("2025/association.toml")).unwrap();
    let y = Year::load(&d.join("2025/exercice.json")).unwrap();
    crate::export::write_xlsx(&a, &y, true, &out.join("2025.xlsx")).unwrap();
}

#[test]
fn situation_of_owners() {
    let (a, mut y) = small_2026();
    y.transfers.push(Transfer {
        date: chrono::NaiveDate::from_ymd_opt(2026, 3, 1).unwrap(),
        label: "t".into(),
        from: "B".into(),
        to: "S".into(),
        amount: dec!(30),
    });
    let on = chrono::NaiveDate::from_ymd_opt(2027, 3, 1).unwrap();
    let d = crate::letters::situation_data(&a, &y, on, true).unwrap();
    let c = crate::compta::close(&a, &y).unwrap();
    let sum: Decimal = c.balances.values().sum();
    assert_eq!(d["doc"]["total"]["text"], crate::letters::eur(sum));
    let rows = d["doc"]["rows"].as_array().unwrap();
    assert!(rows.iter().any(|r| r["amount"]["neg"] == true), "a debtor is flagged for red");
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/export-sample");
    let f = crate::letters::write_situation(&a, &y, on, true, &out).unwrap();
    assert!(std::fs::read(f).unwrap().starts_with(b"%PDF"));
    let Some(dd) = data() else { return };
    let a = Association::load(&dd.join("2025/association.toml")).unwrap();
    let y = Year::load(&dd.join("2025/exercice.json")).unwrap();
    crate::letters::write_situation(&a, &y, on, false, &out).unwrap();
}

#[test]
fn edit_entries_payables_and_transfers() {
    use crate::folder::Folder;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-edit");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("association.toml"), SMALL).unwrap();
    let y2025: Year = serde_json::from_value(serde_json::json!({
        "year": 2025, "ag_date": "2025-04-26",
        "opening": { "bank": "100", "members": { "K": "100" },
                     "payables": [{ "id": "2024-goudron", "label": "Goudron 2024", "category": "route", "exercice": 2024, "amount": "100" }] },
        "entries": [{ "date": "2025-03-01", "label": "CHQ 123", "amount": "250", "note": "propriétaire non indiqué" }],
    }))
    .unwrap();
    y2025.save(&dir.join("2025.json")).unwrap();
    // earlier layout, with generated files: opening moves everything into 2025/
    std::fs::create_dir_all(dir.join("courriers/2025/appels")).unwrap();
    std::fs::write(dir.join("courriers/2025/appels/appel-2025-K.pdf"), "pdf").unwrap();
    std::fs::create_dir_all(dir.join("exports")).unwrap();
    std::fs::write(dir.join("exports/compta-2025.xlsx"), "xlsx").unwrap();
    let f = Folder::open(&dir).unwrap();
    for (gone, there) in [("2025.json", "2025/exercice.json"), ("courriers", "2025/appels/appel-2025-K.pdf"), ("exports", "2025/compta-2025.xlsx")] {
        assert!(!dir.join(gone).exists() && dir.join(there).exists(), "{there}");
    }
    assert_eq!(f.years(), vec![2025]);
    let d = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
    let line = |y: &Year, i: usize| (i, y.entries[i].clone());

    // an unassigned line blocks the closing
    assert!(f.close_year(2025).unwrap_err().to_string().contains("à affecter"));

    // assign it to S: note dropped
    let y = f.year(2025).unwrap();
    let mut e = y.entries[0].clone();
    e.member = Some("S".into());
    f.put_entry(2025, Some(line(&y, 0)), Some(e.clone())).unwrap();
    assert_eq!(f.year(2025).unwrap().entries[0].note, None);
    // a stale edit (screen showing the old line) is refused
    assert!(f.put_entry(2025, Some(line(&y, 0)), Some(e.clone())).unwrap_err().to_string().contains("rechargez"));

    // checks: two assignments, unknown member, zero amount, date outside the year, debt paid twice
    let base = Entry { date: d("2025-05-01"), label: "x".into(), amount: dec!(-100), member: None, category: None, settles: vec![], note: None, documents: vec![] };
    for (bad, why) in [
        (Entry { member: Some("K".into()), category: Some("route".into()), ..base.clone() }, "un seul choix"),
        (Entry { member: Some("Z".into()), ..base.clone() }, "inconnu"),
        (Entry { amount: dec!(0), category: Some("route".into()), ..base.clone() }, "montant nul"),
        (Entry { date: d("2024-12-31"), category: Some("route".into()), ..base.clone() }, "hors de l'exercice"),
    ] {
        assert!(f.put_entry(2025, None, Some(bad)).unwrap_err().to_string().contains(why), "{why}");
    }
    let pay = Entry { settles: vec!["2024-goudron".into()], ..base.clone() };
    f.put_entry(2025, None, Some(pay.clone())).unwrap();
    assert!(f.put_entry(2025, None, Some(pay)).unwrap_err().to_string().contains("deux fois"));

    // delete the payment line
    let y = f.year(2025).unwrap();
    f.put_entry(2025, Some(line(&y, 1)), None).unwrap();
    assert_eq!(f.year(2025).unwrap().entries.len(), 1);

    // payables of this year: add (id from label, unique), edit (id kept), delete; carried ones untouchable
    let snow = Payable { id: String::new(), label: "Neige 2025-2026".into(), category: "route".into(), exercice: 0, amount: dec!(3500) };
    f.put_payable(2025, None, Some(snow.clone())).unwrap();
    f.put_payable(2025, None, Some(snow.clone())).unwrap();
    let ids: Vec<String> = f.year(2025).unwrap().payables.iter().map(|p| p.id.clone()).collect();
    assert_eq!(ids, vec!["2025-neige2025-2026", "2025-neige2025-2026-2"]);
    assert_eq!(f.year(2025).unwrap().payables[0].exercice, 2025);
    f.put_payable(2025, Some(&ids[0]), Some(Payable { amount: dec!(3000), label: "Neige (estimation)".into(), ..snow.clone() })).unwrap();
    let p = &f.year(2025).unwrap().payables[0];
    assert_eq!((p.id.as_str(), p.amount), ("2025-neige2025-2026", dec!(3000)));
    f.put_payable(2025, Some(&ids[1]), None).unwrap();
    assert!(f.put_payable(2025, Some("2024-goudron"), None).is_err());
    assert!(f.put_payable(2025, None, Some(Payable { amount: dec!(0), ..snow })).is_err());

    // transfers
    let t = Transfer { date: d("2025-06-01"), label: "Reprise".into(), from: "K".into(), to: "S".into(), amount: dec!(10) };
    f.put_transfer(2025, None, Some(t.clone())).unwrap();
    assert!(f.put_transfer(2025, None, Some(Transfer { to: "K".into(), ..t.clone() })).is_err());
    f.put_transfer(2025, Some((0, t)), None).unwrap();

    // all assigned: closing works, then everything is locked
    f.close_year(2025).unwrap();
    assert!(dir.join("2026/exercice.json").exists()); // closing prepared 2026 in its own folder
    assert_eq!(f.years(), vec![2025, 2026]);
    assert!(f.put_entry(2025, None, Some(Entry { category: Some("route".into()), ..base })).is_err());
}

#[test]
fn history_matches_the_sheets() {
    use crate::folder::Folder;
    let Some(d) = data() else { return };
    let f = Folder::open(&d).unwrap();
    if !f.years().contains(&2022) {
        return;
    }
    for year in [2022, 2023, 2024] {
        let (a, y) = (f.assoc(year).unwrap(), f.year(year).unwrap());
        assert!(y.closed);
        assert_eq!(validate(&a, &y), Vec::<String>::new(), "{year}");
        let exp: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(fixture(&format!("expected-{year}.json"))).unwrap()).unwrap();
        let c = close(&a, &y).unwrap();
        assert_eq!(c.total, money(&exp["realized"]), "{year} réalisé");
        assert_eq!(c.bank, money(&exp["bank"]), "{year} banque");
        for (m, v) in exp["balances"].as_object().unwrap() {
            let got = c.balances.get(m).copied().unwrap_or_default();
            assert!((got - money(v)).abs() <= dec!(0.01), "{year} {m}: {got} vs {v}");
        }
        assert_eq!(c.gap(), opening_gap(&y), "{year}: control constant over the year");
    }
    // the sheets follow from one another except where they did not (known breaks), and 2025 follows 2024
    let diffs = |y| f.carry_differences(y).unwrap().join("\n");
    let eur = crate::letters::eur;
    let bank = format!("banque : {} au lieu de {}", eur(dec!(5727.24)), eur(dec!(4367.27)));
    assert!(diffs(2023).starts_with(&bank), "{}", diffs(2023));
    assert!(diffs(2024).contains("absente de la clôture 2023") && !diffs(2024).contains("banque"), "{}", diffs(2024)); // a 2023 debt never counted in 2023
    // otherwise only the sheets' rounding (each owner's charge rounded on its own): a cent at most
    for y in [2023, 2024, 2025] {
        for d in f.carry_differences(y).unwrap().iter().filter(|d| d.starts_with("solde")) {
            let (g, e) = d.split_once(" au lieu de ").unwrap();
            let n = |s: &str| Decimal::from_str(&s.rsplit(" : ").next().unwrap().chars().filter(|c| c.is_ascii_digit() || *c == ',' || *c == '-').collect::<String>().replace(',', ".")).unwrap();
            assert!((n(g) - n(e)).abs() <= dec!(0.01), "{y}: {d}");
        }
    }
}

#[test]
fn suggestions_for_lines_to_assign() {
    use crate::suggest::suggest;
    let d = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
    let line = |date: &str, label: &str, amount: Decimal| Entry { date: d(date), label: label.into(), amount, member: None, category: None, settles: vec![], note: None, documents: vec![] };
    let a = small(2025);
    let past: Year = serde_json::from_value(serde_json::json!({
        "year": 2024, "opening": { "bank": "0", "members": {} },
        "entries": [
            { "date": "2024-03-01", "label": "FACT SGT2402", "amount": "-3.88", "category": "route" },
            { "date": "2024-05-02", "label": "VIR KEEPER JOHN", "amount": "480", "member": "K" },
        ],
    }))
    .unwrap();
    let y: Year = serde_json::from_value(serde_json::json!({
        "year": 2025, "ag_date": "2025-04-26",
        "opening": { "bank": "100", "members": { "S": "-30" },
                     "payables": [{ "id": "2024-goudron", "label": "Goudron 2024", "category": "route", "exercice": 2024, "amount": "1200" }] },
        "budget": { "route": "1000" },
    }))
    .unwrap();
    let s = |e: &Entry| suggest(&a, &y, std::slice::from_ref(&past), e);

    // 1. exactly an open debt → settles it
    let g = s(&line("2025-02-01", "CHEQUE 123", dec!(-1200))).unwrap();
    assert_eq!(g.entry.settles, vec!["2024-goudron"]);
    //    or close to it: the invoice came in a little above the estimate
    let g = s(&line("2025-02-01", "CHEQUE 124", dec!(-1230))).unwrap();
    assert_eq!(g.entry.settles, vec!["2024-goudron"]);
    assert!(g.why.contains("proche"), "{}", g.why);
    // 2. exactly what an owner still has to pay (S: 500 share + 30 owed)
    let g = s(&line("2025-05-01", "REM CHQ", dec!(530))).unwrap();
    assert_eq!((g.entry.member.as_deref(), g.why.contains("reste à payer")), (Some("S"), true));
    // 3. close to a past line: bank fee up 10 cents → same category
    let g = s(&line("2025-01-01", "FACT SGT2501", dec!(-3.98))).unwrap();
    assert_eq!(g.entry.category.as_deref(), Some("route"));
    assert!(g.why.starts_with("montant proche"), "{}", g.why);
    //    same payer wording, amount changed a bit
    assert_eq!(s(&line("2025-05-03", "VIR KEEPER J", dec!(500))).unwrap().entry.member.as_deref(), Some("K"));
    // nothing close enough, wrong direction, or already assigned: no suggestion
    assert!(s(&line("2025-01-01", "FACT", dec!(-50))).is_none());
    assert!(s(&line("2025-01-01", "FACT", dec!(3.88))).is_none());
    let mut done = line("2025-01-01", "FACT", dec!(-3.88));
    done.category = Some("route".into());
    assert!(s(&done).is_none());
    // the suggested line is the original with the assignment set
    let e = line("2025-01-01", "FACT SGT2501", dec!(-3.98));
    assert_eq!(Entry { category: None, ..s(&e).unwrap().entry }, e);
}

#[test]
fn suggestions_on_the_real_years() {
    use crate::folder::Folder;
    let Some(d) = data() else { return };
    let f = Folder::open(&d).unwrap();
    for year in [2023, 2024, 2025] {
        if !f.years().contains(&year) {
            continue;
        }
        let (a, mut y) = (f.assoc(year).unwrap(), f.year(year).unwrap());
        let history: Vec<Year> = f.years().into_iter().filter(|&h| h < year).map(|h| f.year(h).unwrap()).collect();
        // take back each line's assignment in turn: the suggestion is the real one, or none
        let (mut right, mut none) = (0, 0);
        for i in 0..y.entries.len() {
            let e = y.entries[i].clone();
            y.entries[i] = Entry { member: None, category: None, settles: vec![], ..e.clone() };
            match crate::suggest::suggest(&a, &y, &history, &y.entries[i]) {
                Some(g) => {
                    assert_eq!((&g.entry.member, &g.entry.category, &g.entry.settles), (&e.member, &e.category, &e.settles), "{year} {}: {}", e.label, g.why);
                    right += 1;
                }
                None => none += 1,
            }
            y.entries[i] = e;
        }
        // never wrong (checked above); silent only when nothing tells (cheques without a name…)
        assert!(right * 100 >= (right + none) * 85, "{year}: {right} suggested, {none} not");
    }
}

#[test]
fn one_payment_settles_several_debts() {
    // three winters of snow removal carried as estimates (3 × 3500), paid at once for less
    let a = small(2025);
    let mut y: Year = serde_json::from_value(serde_json::json!({
        "year": 2025, "ag_date": "2025-04-26",
        "opening": { "bank": "10500", "members": {}, "payables": [
            { "id": "2022-neige", "label": "Neige 2022-2023", "category": "route", "exercice": 2022, "amount": "3500" },
            { "id": "2023-neige", "label": "Neige 2023-2024", "category": "route", "exercice": 2023, "amount": "3500" },
            { "id": "2024-neige", "label": "Neige 2024-2025", "category": "route", "exercice": 2024, "amount": "3500" },
        ] },
        "budget": { "route": "1000" },
        "entries": [{ "date": "2025-12-10", "label": "CHEQUE", "amount": "-3538.27",
                      "settles": ["2022-neige", "2023-neige", "2024-neige"] }],
    }))
    .unwrap();
    let before = crate::compta::opening_gap(&y);
    let c = crate::compta::close(&a, &y).unwrap();
    // no debt left; the estimates were too high: the difference comes back to the owners this year
    assert!(c.open_payables.is_empty());
    assert_eq!(c.realized["route"], dec!(-6961.73));
    assert_eq!(c.bank, dec!(6961.73));
    assert_eq!(c.gap(), before);

    // file form: a list for several, a plain id for one (as before)
    let json = serde_json::to_value(&y.entries[0]).unwrap();
    assert_eq!(json["settles"], serde_json::json!(["2022-neige", "2023-neige", "2024-neige"]));
    let one = Entry { settles: vec!["2022-neige".into()], ..y.entries[0].clone() };
    assert_eq!(serde_json::to_value(&one).unwrap()["settles"], "2022-neige");
    assert_eq!(serde_json::from_value::<Entry>(serde_json::to_value(&one).unwrap()).unwrap(), one);

    // debts of different budget lines cannot be paid together (where would the difference go?)
    y.opening.payables[2].category = "egouts".into();
    let errs = crate::compta::validate(&a, &y);
    assert!(errs.iter().any(|e| e.contains("même poste")), "{errs:?}");
}

#[test]
fn undo_takes_back_actions_in_turn() {
    use crate::folder::Folder;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-undo");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("association.toml"), SMALL).unwrap();
    let y2025: Year = serde_json::from_value(serde_json::json!({
        "year": 2025, "ag_date": "2025-04-26",
        "opening": { "bank": "100", "members": { "K": "100" } },
        "budget": { "route": "1000" },
        "entries": [{ "date": "2025-03-01", "label": "VIR K", "amount": "400", "member": "K" }],
    }))
    .unwrap();
    y2025.save(&dir.join("2025.json")).unwrap();
    let f = Folder::open(&dir).unwrap();
    let read = |y: i32| std::fs::read_to_string(dir.join(format!("{y}/exercice.json"))).unwrap();
    let start = read(2025);
    assert_eq!(f.last_action(), None);

    // 1. prepare 2026 (a new year folder), 2. a line in 2025 (refreshes the 2026 opening)
    f.record("préparation 2026", |f| f.create_next(2025)).unwrap();
    std::fs::write(dir.join("2026/appel.pdf"), "pdf").unwrap(); // a generated file in the new year
    let with_2026 = read(2026);
    let line = Entry { date: chrono::NaiveDate::from_ymd_opt(2025, 6, 1).unwrap(), label: "Goudron".into(), amount: dec!(-200), member: None, category: Some("route".into()), settles: vec![], note: None, documents: vec![] };
    f.record("ajout Goudron", |f| f.put_entry(2025, None, Some(line.clone()))).unwrap();
    assert_ne!(read(2026), with_2026);
    // a refused action changes nothing and leaves no step
    assert!(f.record("refusé", |f| f.put_entry(2025, None, Some(Entry { amount: dec!(0), ..line.clone() }))).is_err());
    assert_eq!(f.last_action().as_deref(), Some("ajout Goudron"));

    // undo the line: 2025 and the 2026 opening are back
    assert_eq!(f.undo().unwrap().as_deref(), Some("ajout Goudron"));
    assert_eq!((read(2025), read(2026)), (start.clone(), with_2026));
    // undo the preparation: 2026 is gone (its folder stays for the file made there)
    assert_eq!(f.undo().unwrap().as_deref(), Some("préparation 2026"));
    assert_eq!(f.years(), vec![2025]);
    assert!(dir.join("2026/appel.pdf").exists() && !dir.join("2026/exercice.json").exists());
    assert_eq!(read(2025), start);
    assert_eq!(f.undo().unwrap(), None);
}

#[test]
fn documents_belong_to_one_line_at_most() {
    use crate::folder::{Folder, JUSTIFICATIFS as J, RELEVES};
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-documents");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("in")).unwrap();
    std::fs::write(dir.join("association.toml"), SMALL).unwrap();
    let y2025: Year = serde_json::from_value(serde_json::json!({
        "year": 2025, "opening": { "bank": "100", "members": { "K": "100" } },
        "entries": [{ "date": "2025-03-01", "label": "Goudron", "amount": "-50", "category": "route" },
                    { "date": "2025-04-01", "label": "Élagage", "amount": "-30", "category": "route" }],
    }))
    .unwrap();
    y2025.save(&dir.join("2025.json")).unwrap();
    for n in ["facture.pdf", "ticket.JPG", "notes.txt"] {
        std::fs::write(dir.join("in").join(n), n).unwrap();
    }
    let f = Folder::open(&dir).unwrap();
    let gap = || compta_gap(&f);
    let before = gap();

    // upload: PDFs and images only; a taken name gets a number
    assert!(f.add_documents(2025, J, &[dir.join("in/notes.txt")]).is_err());
    assert_eq!(f.add_documents(2025, J, &[dir.join("in/facture.pdf"), dir.join("in/ticket.JPG")]).unwrap(), ["facture.pdf", "ticket.JPG"]);
    assert_eq!(f.add_documents(2025, J, &[dir.join("in/facture.pdf")]).unwrap(), ["facture (2).pdf"]);
    assert_eq!(f.documents(2025, J), ["facture (2).pdf", "facture.pdf", "ticket.JPG"]);
    assert!(f.document(2025, J, "../exercice.json").is_err());

    // two documents on line 0; moving one to line 1 takes it off line 0
    let y = f.year(2025).unwrap();
    let e0 = Entry { documents: vec!["facture.pdf".into(), "ticket.JPG".into()], ..y.entries[0].clone() };
    f.put_entry(2025, Some((0, y.entries[0].clone())), Some(e0.clone())).unwrap();
    f.link_document(2025, "ticket.JPG", Some((1, y.entries[1].clone()))).unwrap();
    let y = f.year(2025).unwrap();
    assert_eq!((y.entries[0].documents.clone(), y.entries[1].documents.clone()), (vec!["facture.pdf".to_string()], vec!["ticket.JPG".to_string()]));
    // the same document on two lines, or a missing one, is refused
    let twice = Entry { documents: vec!["facture.pdf".into()], ..y.entries[1].clone() };
    assert!(f.put_entry(2025, Some((1, y.entries[1].clone())), Some(twice)).is_err());
    let missing = Entry { documents: vec!["absent.pdf".into()], ..y.entries[1].clone() };
    assert!(f.put_entry(2025, Some((1, y.entries[1].clone())), Some(missing)).is_err());
    assert_eq!(gap(), before, "documents do not move figures");

    // a linked document is not deleted; once unlinked it is
    assert!(f.delete_document(2025, J, "ticket.JPG").is_err());
    f.link_document(2025, "ticket.JPG", None).unwrap();
    f.delete_document(2025, J, "ticket.JPG").unwrap();
    assert_eq!(f.documents(2025, J), ["facture (2).pdf", "facture.pdf"]);

    // bank statements: their own folder, never linked, deleted freely; unknown kinds refused
    assert_eq!(f.add_documents(2025, RELEVES, &[dir.join("in/facture.pdf")]).unwrap(), ["facture.pdf"]);
    assert_eq!(f.documents(2025, RELEVES), ["facture.pdf"]);
    assert!(f.add_documents(2025, "..", &[dir.join("in/facture.pdf")]).is_err());
    assert!(f.document(2025, "..", "2025/exercice.json").is_err());
    f.delete_document(2025, RELEVES, "facture.pdf").unwrap();
    assert!(f.documents(2025, RELEVES).is_empty());
    assert_eq!(f.documents(2025, J), ["facture (2).pdf", "facture.pdf"]);
}

fn compta_gap(f: &crate::folder::Folder) -> Decimal {
    close(&f.assoc(2025).unwrap(), &f.year(2025).unwrap()).unwrap().gap()
}
