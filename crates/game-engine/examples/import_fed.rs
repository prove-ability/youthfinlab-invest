//! Convert the three official H.10 KRW HTML tables, preserving all four decimals.
use game_engine::timeline::fx::{Fix, Rates};
use sha2::{Digest, Sha256};
use std::{env, fs, path::Path};

fn plain(cell: &str) -> String {
    let mut tag = false;
    cell.chars()
        .filter(|c| match c {
            '<' => {
                tag = true;
                false
            }
            '>' => {
                tag = false;
                false
            }
            _ => !tag,
        })
        .collect::<String>()
        .replace("&nbsp;", "")
        .trim()
        .to_uppercase()
}
fn date(s: &str) -> Option<u32> {
    let a: Vec<_> = s.split('-').collect();
    if a.len() != 3 || a[2].len() != 2 {
        return None;
    }
    let year = a[2].parse::<u32>().ok()?;
    let month = [
        "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
    ]
    .iter()
    .position(|m| *m == a[1])? as u32
        + 1;
    let day = a[0].parse::<u32>().ok()?;
    if !(1..=31).contains(&day) {
        return None;
    }
    Some(((if year >= 81 { 1900 } else { 2000 }) + year) * 10000 + month * 100 + day)
}
fn rate(s: &str) -> Option<u32> {
    let (whole, frac) = s.split_once('.')?;
    if frac.len() != 4 || !s.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return None;
    }
    let n = whole
        .parse::<u32>()
        .ok()?
        .checked_mul(10000)?
        .checked_add(frac.parse::<u32>().ok()?)?;
    (n > 0).then_some(n)
}
fn parse(html: &str) -> Result<Vec<(u32, Option<u32>)>, String> {
    if !(html.contains("WON/US$") || html.contains("Historical Rates for the South Korean Won")) {
        return Err("unexpected table".into());
    }
    let mut rows = Vec::new();
    for row in html.split("</tr>") {
        let Some((_, cells)) = row.rsplit_once("<th ") else {
            continue;
        };
        if !(cells.contains("axis=\"Date\"") || cells.contains("headers=\"a1\"")) {
            continue;
        }
        let (header, value) = cells.split_once("</th>").ok_or("header")?;
        let d = plain(header.split_once('>').ok_or("date cell")?.1);
        let v = plain(value.split_once("</td>").ok_or("rate cell")?.0);
        let day = date(&d).ok_or_else(|| format!("invalid date {d}"))?;
        let price = if v == "ND" {
            None
        } else {
            Some(rate(&v).ok_or_else(|| format!("invalid rate {day} {v}"))?)
        };
        rows.push((day, price));
    }
    if rows.is_empty() {
        return Err("empty table".into());
    }
    Ok(rows)
}
fn main() -> Result<(), String> {
    let args: Vec<_> = env::args().collect();
    if args.len() != 3 {
        return Err("import_fed INPUT_DIR OUTPUT_FILE".into());
    }
    let mut rows = Vec::new();
    for file in ["fed89.html", "fed96.html", "fed.html"] {
        let raw = fs::read(Path::new(&args[1]).join(file)).map_err(|e| e.to_string())?;
        let part = parse(&String::from_utf8_lossy(&raw))?;
        println!(
            "{file} rows={} sha256={:x}",
            part.len(),
            Sha256::digest(raw)
        );
        rows.extend(part);
    }
    rows.retain(|r| r.0 <= 20261211);
    if rows.len() != 11915 || rows[0].0 != 19810413 || rows.windows(2).any(|w| w[0].0 >= w[1].0) {
        return Err("bad archive order".into());
    }
    let mut out = Vec::new();
    for &(d, p) in &rows {
        if let Some(n) = p {
            out.extend(d.to_le_bytes());
            out.extend(n.to_le_bytes());
        }
    }
    let table = Rates::federal_reserve(&out).map_err(|e| format!("{e:?}"))?;
    for &(date, rate) in &[
        (19810413, 6754000),
        (20080915, 11178500),
        (20240307, 13243000),
    ] {
        if table.at(date, game_engine::timeline::Currency::USD) != Ok(Fix { date, rate }) {
            return Err("anchor mismatch".into());
        }
    }
    println!(
        "through {} observations={} ND={} sha256={:x}",
        rows.last().unwrap().0,
        out.len() / 8,
        rows.len() - out.len() / 8,
        Sha256::digest(&out)
    );
    fs::write(&args[2], out).map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_precision() {
        assert_eq!(rate("1324.3000"), Some(13243000));
        for bad in ["0.0000", "1.01", "NaN", "999999999.0000", "-12.1200"] {
            assert_eq!(rate(bad), None);
        }
    }
    #[test]
    fn legacy_and_modern() {
        let html = r#"WON/US$<tr><th axis="Date">13-<ABBR>Apr-</ABBR>81&nbsp;</th><td>675.4000</td></tr>
        <tr><th headers="a1">1-JAN-01</th><td>ND</td></tr>"#;
        assert_eq!(
            parse(html).unwrap(),
            vec![(19810413, Some(6754000)), (20010101, None)]
        );
        assert!(parse(&html.replace("ND", "bad")).is_err());
        assert!(parse("WON/US$").is_err());
    }
}
