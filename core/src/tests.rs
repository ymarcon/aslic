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
    d.join("2025.json").exists().then_some(d)
}

fn expected(d: &std::path::Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(d.join("expected-2025.json")).unwrap()).unwrap()
}

fn money(v: &serde_json::Value) -> Decimal {
    Decimal::from_str(v.as_str().unwrap()).unwrap()
}

#[test]
fn shares_match_the_sheet() {
    let Some(d) = data() else { return };
    let a = Association::load(&d.join("association.toml")).unwrap();
    let s = shares(&a, 2025).unwrap();
    assert_eq!(s.values().sum::<Decimal>().round_dp(9), dec!(1000));
    for (m, v) in expected(&d)["shares"].as_object().unwrap() {
        let want = Decimal::from_str(v.as_str().unwrap()).unwrap();
        assert!((s[m] - want).abs() < dec!(0.000001), "{m}: {} vs {want}", s[m]);
    }
}

#[test]
fn closing_2025_matches_the_sheet() {
    let Some(d) = data() else { return };
    let a = Association::load(&d.join("association.toml")).unwrap();
    let y = Year::load(&d.join("2025.json")).unwrap();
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
    let a = Association::load(&d.join("association.toml")).unwrap();
    let y = Year::load(&d.join("2025.json")).unwrap();
    let calls = calls(&a, 2025, &y.budget, &y.opening.members).unwrap();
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
    let a = Association::load(&d.join("association.toml")).unwrap();
    let y = Year::load(&d.join("2025.json")).unwrap();
    let mut empty = Year { entries: vec![], payables: vec![], ..y.clone() };
    let imp = import::parse(&std::fs::read_to_string(d.join("compta-2025.csv")).unwrap(), &a, &empty).unwrap();

    // one cheque in the sheet has no owner in column A: reported, not guessed
    assert_eq!(imp.errors.len(), 1, "{:?}", imp.errors);
    assert!(imp.errors[0].1.contains("propriétaire"));
    let (ne, np) = import::merge(&mut empty, imp).unwrap();
    assert_eq!((ne, np), (y.entries.len() - 1, 1));
    // importing the same file twice adds nothing
    let again = import::parse(&std::fs::read_to_string(d.join("compta-2025.csv")).unwrap(), &a, &empty).unwrap();
    assert_eq!(import::merge(&mut empty, again).unwrap(), (0, 0));
    for e in &empty.entries {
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
    let a = Association::load(&d.join("association.toml")).unwrap();
    let y = Year::load(&d.join("2025.json")).unwrap();
    let on = chrono::NaiveDate::from_ymd_opt(2025, 5, 1).unwrap();
    let exp = expected(&d);

    // call as sent before any 2025 payment: 2 dwellings on A+B, 1062.48 − 669.14 credit = 393.34 (sheet "Appel")
    let before = Year { entries: vec![], ..y.clone() };
    let docs: Vec<_> = a.members.iter().map(|m| call_data(&a, &before, &m.id, on).unwrap()).collect();
    assert!(docs.iter().any(|c| c["doc"]["result"] == "393,34\u{A0}€" && c["doc"]["share"] == "1\u{202F}062,48\u{A0}€"));
    assert!(docs.iter().all(|c| !c["doc"]["body"].as_str().unwrap().contains('{')), "placeholder left");

    // statement: final line = sheet balance (± 1 cent)
    for m in &a.members {
        let s = statement_data(&a, &y, &m.id, on).unwrap();
        let shown = s["doc"]["result"].as_str().unwrap().replace(['\u{202F}', '\u{A0}', '€'], "").replace(',', ".");
        let want = money(&exp["balances"][&m.id]).abs();
        assert!((Decimal::from_str(&shown).unwrap() - want).abs() <= dec!(0.01), "{}: {shown} vs {want}", m.id);
    }

    // render one of each, kept in target/ for a visual check
    let pdfs = render(&[docs[0].clone(), statement_data(&a, &y, &a.members[0].id, on).unwrap()]).unwrap();
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/letters-sample");
    std::fs::create_dir_all(&out).unwrap();
    for (i, pdf) in pdfs.iter().enumerate() {
        assert!(pdf.starts_with(b"%PDF"));
        std::fs::write(out.join(format!("{i}.pdf")), pdf).unwrap();
    }
    let files = write_all(&a, &y, "statement", on, &out).unwrap();
    assert_eq!(files.len(), a.members.len());
    assert!(write_all(&a, &y, "autre", on, &out).is_err());
}
