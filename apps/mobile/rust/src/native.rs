//! App-specific native resource. Also compiled into the isolated Exact mobile carrier.
use super::{Value, desk};
use game_engine::timeline::{global::Global, *};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

fn won(v: i64) -> String {
    let mut a = String::new();
    for (i, c) in v.unsigned_abs().to_string().chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            a.push(',');
        }
        a.push(c);
    }
    if v < 0 {
        a.push('-');
    }
    a.chars().rev().collect::<String>() + "원"
}
fn usd(c: i64) -> String {
    format!("${}.{:02}", c / 100, c % 100)
}
fn pct(bp: i64) -> String {
    format!(
        "{}{}.{:02}%",
        if bp < 0 {
            "-"
        } else if bp > 0 {
            "+"
        } else {
            ""
        },
        bp.abs() / 100,
        bp.abs() % 100
    )
}
fn save(path: &Path, log: &str, g: &Global) -> io::Result<()> {
    let bytes = g.save().map_err(|_| io::ErrorKind::InvalidData)?;
    let mut data = log.as_bytes().to_vec();
    data.push(10);
    data.extend(bytes);
    atomic(path, &data)
}
fn atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    if fs::read(path).ok().as_deref() == Some(data) {
        return Ok(());
    }
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension("tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    fs::rename(tmp, path)
}
fn restore(path: &Path) -> Option<String> {
    let bytes = match fs::read(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Some(String::new()),
        other => other.ok()?,
    };
    let n = bytes.iter().position(|b| *b == 10)?;
    let log = std::str::from_utf8(&bytes[..n]).ok()?;
    if desk::replay(log).ok()?.save().ok()? != bytes[n + 1..] {
        return None;
    }
    Some(log.into())
}

fn android_files() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("YFL_FILES_DIR") {
        return Some(PathBuf::from(path));
    }
    // Android native translation may isolate the ARM libc environment from ART.
    // Resolve only this package's private directory for the process profile.
    #[cfg(target_os = "android")]
    {
        use std::os::unix::fs::MetadataExt;
        let uid = fs::metadata("/proc/self").ok()?.uid();
        let base = PathBuf::from(format!(
            "/data/user/{}/com.youthfinlab.mobile",
            uid / 100_000
        ));
        if fs::metadata(&base).ok()?.uid() == uid {
            return Some(base.join("files"));
        }
    }
    None
}

pub fn file() -> Option<PathBuf> {
    let folder = if cfg!(target_os = "ios") {
        PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support")
    } else {
        android_files()?
    };
    Some(folder.join("invest-practice-v1.save"))
}
pub fn answer(path: Option<&Path>, args: &[u8]) -> Option<Vec<u8>> {
    let Value::List(args) = Value::from_bytes(args).ok()? else {
        return None;
    };
    if args.len() != 3 {
        return None;
    }
    let key = args[0].as_str()?;
    let side = args[1].as_str()?;
    let n = args[2].as_number()?;
    if side.len() != 1 || !"abABxX".contains(side) || n.fract() != 0. || !(1.0..=9.).contains(&n) {
        return None;
    }
    let qty = n as i64;
    let mut status = "자동 저장";
    let history = if key == "~" {
        if let Some(p) = path {
            restore(p).unwrap_or_else(|| {
                status = "복구 실패";
                String::new()
            })
        } else {
            String::new()
        }
    } else {
        key.to_owned()
    };
    let g = desk::replay(&history).ok()?;
    if let Some(p) = path {
        if key != "~" && save(p, &history, &g).is_err() {
            status = "저장 실패";
        }
    } else {
        status = "세션 전용";
    }
    let step = g.history().len() - 1;
    let close = g.current();
    let us = close.market == Currency::USD;
    let day = g.visible(close.market).last()?;
    let prices = |i: usize| day.quotes[i].bar.as_ref().map_or(0, |b| b.close);
    let format_price = |i: usize| match prices(i) {
        0 => "상장폐지".to_owned(),
        p if us => usd(p),
        p => won(p),
    };
    let positions = g.positions(close.market);
    let holdings = |market| {
        format!(
            "{}주  /  {}주",
            g.positions(market)[0].qty,
            g.positions(market)[1].qty
        )
    };
    let code = side.as_bytes()[0];
    let r = g.report();
    let preview = g.preview(desk::instruction(&g, code, qty).ok()?);
    let exchange = side == "x" || side == "X";
    let cost = prices(usize::from(matches!(code, b'b' | b'B'))) * qty;
    let convert = if exchange {
        qty * 100
    } else if us && code.is_ascii_lowercase() {
        (cost - r.cents).max(0)
    } else {
        0
    };
    let raw = convert * i64::from(close.fix.rate);
    let fee = (raw * i64::from(desk::FEE) + 9999999999) / 10000000000;
    let amount = if exchange {
        won(if side == "x" {
            (raw + 999999) / 1000000 + fee
        } else {
            raw / 1000000 - fee
        })
    } else if us {
        usd(cost)
    } else {
        won(cost)
    };
    let (issue, remaining) = match preview {
        Ok(_) if history.len() >= 490 + 2 * step => ("다음 장으로 이동해 주세요", String::new()),
        Ok(p) => ("", format!("{}  ·  {}", won(p.won), usd(p.cents))),
        Err(e) => (
            match e {
                Error::Finished => "투자가 종료됐어요",
                Error::Delisted => "상장폐지된 종목이에요",
                Error::Holdings => "보유 수량이 부족해요",
                Error::Funds if side == "X" => "달러가 부족해요",
                Error::Funds => "원화가 부족해요",
                _ => "수량을 확인해 주세요",
            },
            String::new(),
        ),
    };
    let (event, story, stamp, label) = desk::labels(&g);
    let receipt = if g.finished() {
        String::new()
    } else {
        format!("{history}{side}{qty}")
    };
    let cols = vec![
        Value::from(format!("{key}:{side}:{qty}")),
        Value::Number(step as f64),
        Value::Bool(us),
        Value::Bool(g.finished()),
        Value::from(stamp),
        Value::from(won(r.assets)),
        Value::from(won(r.assets - 100000)),
        Value::from(pct(r.return_bps)),
        Value::from(won(r.won)),
        Value::from(usd(r.cents)),
        Value::from(label),
        Value::Number(step.div_ceil(2) as f64),
        Value::str(event),
        Value::from(story),
        Value::from(format_price(0)),
        Value::from(format_price(1)),
        Value::from(format!("{}주", positions[0].qty)),
        Value::from(format!("{}주", positions[1].qty)),
        Value::Bool(prices(1) == 0),
        Value::str(if us {
            "오로라 모터스"
        } else {
            "새싹테크"
        }),
        Value::str(if us {
            "웨스트 항공"
        } else {
            "든든산업"
        }),
        Value::from(holdings(Currency::KRW)),
        Value::from(holdings(Currency::USD)),
        Value::from(won(r.kr_stock)),
        Value::from(won(r.us_stock)),
        Value::from(won(r.fx_gain)),
        Value::from(won(r.dividends)),
        Value::from(won(-r.fees)),
        Value::from(won(-r.rounding_loss)),
        Value::from(pct(-r.drawdown_bps)),
        Value::from(format!("{}건", r.trades)),
        Value::str(issue),
        Value::from(if g.finished() { String::new() } else { amount }),
        Value::from(usd(if g.finished() { 0 } else { convert })),
        Value::from(won(if g.finished() { 0 } else { fee })),
        Value::from(remaining),
        Value::from(receipt),
        Value::from(history),
        Value::str(status),
    ];
    Some(Value::record(cols).to_bytes())
}

/// Return only the observation known at this decision and the previous settlement.
pub fn scenario_answer(args: &[u8]) -> Option<Vec<u8>> {
    weekly(None, args)
}
pub fn weekly(path: Option<&Path>, args: &[u8]) -> Option<Vec<u8>> {
    use game_engine::scenario::{TITLES, checkpoint, recover, replay};
    let Value::List(args) = Value::from_bytes(args).ok()? else {
        return None;
    };
    let [key] = args.as_slice() else { return None };
    let request = key.as_str()?;
    let mut status = if path.is_some() {
        "자동 저장"
    } else {
        "세션 전용"
    };
    let flags = if request.starts_with('+') {
        let f = request.get(1..3)?;
        if !f.bytes().all(|c| matches!(c, b'0' | b'1')) {
            return None;
        }
        Some(f)
    } else {
        None
    };
    let input = if flags.is_some() {
        request.get(3..)?
    } else {
        request
    };
    let mut key = input.trim_start_matches(['~', '@']).to_owned();
    if !key.is_ascii() || key.is_empty() {
        return None;
    }
    let slot = key[..1].to_string();
    replay(&slot).ok()?;
    let target = path.map(|p| p.with_file_name(format!("invest-weekly-v1-{slot}.save")));
    if flags.is_some() && (input != key || key.len() < 2) {
        return None;
    }
    if request.starts_with('~') {
        if request.len() != 2 {
            return None;
        }
        if let Some(p) = &target {
            match fs::read(p) {
                Ok(data) => match recover(&slot, &data) {
                    Ok(saved) => key = saved,
                    Err(_) => status = "복구 실패",
                },
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(_) => status = "복구 실패",
            }
        }
    } else if request.starts_with('@') {
        if request.len() != 9 || key.len() != 8 {
            return None;
        }
        let frame = key.pop()?.to_digit(10)? as usize;
        replay(&key).ok()?;
        if frame > 6 {
            return None;
        }
        key.truncate(frame + 1);
        status = "리플레이";
    } else {
        let data = checkpoint(&key).ok()?;
        let changed = target
            .as_ref()
            .is_some_and(|p| fs::read(p).ok().as_ref() != Some(&data));
        if target.as_ref().is_some_and(|p| atomic(p, &data).is_err()) {
            status = "저장 실패";
        } else if let (Some(p), Some(f), true) = (target.as_ref(), flags, changed) {
            use game_engine::scenario::story::{cue, wav};
            if f != "00" {
                let id = cue(&replay(&key).ok()?);
                let mut packet = vec![id, u8::from(f.ends_with('1'))];
                if f.starts_with('1') {
                    packet.extend(wav(id));
                }
                let _ = atomic(&p.with_file_name("story-fx").join("impact.bin"), &packet);
            }
        }
    }
    let s = replay(&key).ok()?;
    let date = s.date;
    let receipt = match s.last {
        None => "첫 주의 종가를 확인하세요".to_string(),
        Some((2, _, _)) => "현금 보유  ·  거래 없음".to_string(),
        Some((id, a, b)) => format!(
            "{}  {} → {}",
            ["INTC", "MSFT"][id],
            usd(a.into()),
            usd(b.into())
        ),
    };
    let delta = s.last.map_or(0, |(_, a, b)| b - a);
    let mut fields = vec![
        Value::str(request),
        Value::str(TITLES[s.chapter]),
        Value::Number(s.step as f64),
        Value::Bool(s.finished()),
        Value::from(format!(
            "{}.{}.{}",
            date / 10000,
            date / 100 % 100,
            date % 100
        )),
        Value::from(usd(s.cash.into())),
        Value::from(usd(s.closes[0].into())),
        Value::from(usd(s.closes[1].into())),
        Value::from(receipt),
        Value::str(s.event()),
        Value::from(usd(s.benchmark.into())),
        Value::from(usd(s.drawdown.into())),
        Value::from(format!("{}회", s.wins)),
        Value::from(format!(
            "{}{}",
            if delta < 0 {
                "-"
            } else if delta > 0 {
                "+"
            } else {
                ""
            },
            usd(delta.abs().into())
        )),
    ];
    fields.extend([
        Value::from(key.clone()),
        Value::str(status),
        Value::from(slot),
        Value::from(s.news()),
        Value::str(s.achievement()),
    ]);
    fields.extend(s.changes.map(|v| Value::Number(v as f64)));
    use game_engine::scenario::story;
    fields.extend(story::scene(&s).map(Value::from));
    fields.push(Value::str(story::ending(&key)));
    Some(Value::record(fields).to_bytes())
}
