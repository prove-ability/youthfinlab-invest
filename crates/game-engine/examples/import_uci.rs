//! Convert only known OHLC fields from the pinned UCI archive. Never read labels.
use std::{
    collections::BTreeMap,
    io::{self, Read},
};
fn cents(s: &str) -> Option<i32> {
    let (a, b) = s.strip_prefix('$')?.split_once('.')?;
    if b.len() != 2 || a.is_empty() || !a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    format!("{a}{b}")
        .parse()
        .ok()
        .filter(|p| (1000..=4000).contains(p))
}
fn parse(input: &str) -> Option<Vec<[i32; 5]>> {
    let mut lines = input.lines();
    if !lines
        .next()?
        .starts_with("quarter,stock,date,open,high,low,close,volume,")
    {
        return None;
    }
    let mut rows = BTreeMap::new();
    for line in lines.filter(|l| !l.trim().is_empty()) {
        let f: Vec<_> = line.split(',').collect();
        let i = match *f.get(1)? {
            "INTC" => 1,
            "MSFT" => 3,
            _ => continue,
        };
        let date: Vec<i32> = f
            .get(2)?
            .split('/')
            .map(str::parse)
            .collect::<Result<_, _>>()
            .ok()?;
        let &[m, d, 2011] = date.as_slice() else {
            return None;
        };
        if !(1..=6).contains(&m) || !(1..=31).contains(&d) {
            return None;
        }
        let day = 20110000 + m * 100 + d;
        let row = rows.entry(day).or_insert([day, 0, 0, 0, 0]);
        if row[i] != 0 {
            return None;
        }
        row[i] = cents(f.get(3)?)?;
        row[i + 1] = cents(f.get(6)?)?;
    }
    let v: Vec<_> = rows.into_values().collect();
    let dates = [
        107, 114, 121, 128, 204, 211, 218, 225, 304, 311, 318, 325, 401, 408, 415, 421, 429, 506,
        513, 520, 527, 603, 610, 617, 624,
    ];
    (v.len() == 25
        && v.iter()
            .zip(dates)
            .all(|(r, d)| r[0] == 20110000 + d && !r.contains(&0)))
    .then_some(v)
}
fn main() {
    let mut s = String::new();
    io::stdin().read_to_string(&mut s).unwrap();
    let v = parse(&s).expect("incomplete or invalid UCI 312");
    println!(
        "// Brown (2013), UCI 312, CC BY 4.0. Filtered weekly opens and closes in cents. See SCENARIOS.md.\npub const WEEKS:[[i32;5];25]={v:?};"
    );
}
#[test]
fn invalid_input() {
    for s in ["$1.2", "20.11", "$12.345", "$-12.12", "$22.0a"] {
        assert_eq!(cents(s), None)
    }
    assert_eq!(cents("$20.01"), Some(2001));
    assert!(parse("bad").is_none());
}

#[test]
fn roundtrip_and_reject_partial_or_duplicate_weeks() {
    mod source {
        include!("../src/weeks.rs");
    }
    let mut csv = String::from("quarter,stock,date,open,high,low,close,volume,next_weeks_close\n");
    for [date, a, b, c, d] in source::WEEKS.into_iter().rev() {
        for (symbol, o, last) in [("INTC", a, b), ("MSFT", c, d)] {
            csv += &format!(
                "1,{symbol},{}/{}/2011,${}.{:02},,,${}.{:02},0,ignored\n",
                date / 100 % 100,
                date % 100,
                o / 100,
                o % 100,
                last / 100,
                last % 100
            );
        }
    }
    assert_eq!(parse(&csv).unwrap(), source::WEEKS);
    assert!(parse(&csv.replacen("INTC", "OTHER", 1)).is_none());
    assert!(parse(&csv.replacen("6/24/2011", "5/124/2011", 1)).is_none());
    assert!(parse(&csv.replacen("6/24/2011", "6/17/2011", 1)).is_none());
    assert!(parse(&csv.replacen("$21.19", "N/A", 1)).is_none());
}
