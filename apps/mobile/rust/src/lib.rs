pub mod native;
pub mod desk;
pub use game_engine as game;
pub mod order;
use exact_data_seam::{DataError, DataSource, Value};
use game::{CAPITAL, Game};

struct Market;
pub fn portfolio(game: &Game) -> Value {
    let Value::Record(response) = snapshot(game) else {
        unreachable!()
    };
    response[1].clone()
}
pub const STORIES: [(&str, &str); 4] = [
    (
        "첫 투자, 얼마나 남길까요?",
        "세 기업의 시작가는 모두 1만 원입니다. 기업의 특성을 살펴보고 현금으로 남길 금액을 정하세요.",
    ),
    (
        "실적은 상승, 대출 심사는 강화",
        "새싹테크 매출은 늘었지만 은행이 대출을 줄이기 시작했습니다. 차입이 많은 기업은 어떤 영향을 받을까요?",
    ),
    (
        "자금난이 번졌어요",
        "은행이 지원책을 발표했습니다. 회복 시점이 불확실한 지금, 마지막으로 투자 비중을 조절하세요.",
    ),
    (
        "회복 속도가 달랐어요",
        "새싹테크는 반등했지만 시작가보다 낮았어요. 생활 수요가 꾸준한 온기생활은 시작가를 넘었어요.",
    ),
];
pub fn won(value: i64) -> String {
    let mut text = String::new();
    for (i, c) in value.abs().to_string().chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            text.push(',');
        }
        text.push(c);
    }
    if value < 0 {
        text.push('-');
    }
    text.chars().rev().collect::<String>() + "원"
}
// Attribute each price move to the shares held at that decision, including positions sold later.
pub fn contributions(game: &Game) -> [i64; 3] {
    std::array::from_fn(|stock| {
        game.history
            .iter()
            .enumerate()
            .map(|(day, r)| {
                r.shares[stock] * (game::PRICES[day + 1][stock] - game::PRICES[day][stock])
            })
            .sum()
    })
}
fn snapshot(game: &Game) -> Value {
    let day = game.history.len();
    let assets = game.assets();
    let gain = assets - CAPITAL;
    let mut fields = vec![
        ("finished", Value::Bool(game.finished())),
        (
            "stage",
            Value::from(if game.finished() {
                "투자 리포트".to_string()
            } else {
                format!("{} / 3차 선택", day + 1)
            }),
        ),
        ("assets", Value::from(won(assets))),
        ("cash", Value::from(format!("현금  {}", won(game.cash)))),
        (
            "profit",
            Value::from(format!(
                "{}  ({:+.2}%)",
                won(gain),
                100.0 * gain as f64 / CAPITAL as f64
            )),
        ),
        ("headline", Value::str(STORIES[day].0)),
        ("news", Value::str(STORIES[day].1)),
        ("message", Value::str(game.message)),
    ];
    for (i, key) in ["tech", "industry", "life"].iter().enumerate() {
        let price = game.quotes()[i];
        fields.push((
            *key,
            Value::from(format!(
                "{}   {}   ·   {}주",
                won(price),
                order::change(day, i),
                game.shares[i]
            )),
        ));
    }
    for (i, key) in ["first", "second", "third"].iter().enumerate() {
        let review = game
            .history
            .get(i)
            .map(|r| {
                format!(
                    "{}차  ·  {}  /  손익 {}\n현금 {}  ·  보유 {} / {} / {}주",
                    i + 1,
                    r.reason,
                    won(r.change),
                    won(r.cash),
                    r.shares[0],
                    r.shares[1],
                    r.shares[2]
                )
            })
            .unwrap_or_default();
        fields.push((*key, Value::from(review)));
    }
    let gains = contributions(game);
    for (key, gain) in ["techGain", "industryGain", "lifeGain"]
        .into_iter()
        .zip(gains)
    {
        fields.push((key, Value::from(won(gain))));
    }
    fields.push(("equity", Value::from(won(assets - game.cash))));
    fields.push(("day", Value::Number(day as f64)));
    envelope(fields)
}
fn envelope(fields: Vec<(&str, Value)>) -> Value {
    // Exact's record ABI carries field order alongside the positional values.
    let order = Value::list(fields.iter().map(|(key, _)| Value::str(key)).collect());
    Value::record(vec![
        Value::list(vec![order]),
        Value::record(fields.into_iter().map(|(_, v)| v).collect()),
    ])
}
impl DataSource for Market {
    fn query(&mut self, source: &str, args: &[Value]) -> Result<Value, DataError> {
        if source == "ticket" {
            let bad = || DataError::BadArguments("expected log, side, lots, price index".into());
            let [log, code, lots, point] = args else {
                return Err(bad());
            };
            let code = code.as_str().ok_or_else(bad)?;
            let lots = lots.as_number().ok_or_else(bad)?;
            let point = point.as_number().ok_or_else(bad)?;
            if code.len() != 1
                || !"abcABC".contains(code)
                || lots.fract() != 0.0
                || !(0.0..=20.0).contains(&lots)
                || point.fract() != 0.0
                || !(0.0..=7.0).contains(&point)
            {
                return Err(bad());
            }
            return Ok(envelope(order::fields(
                log.as_str().ok_or_else(bad)?,
                code,
                lots as usize,
                point as usize,
            )));
        }
        if source != "portfolio" {
            return Err(DataError::UnknownSource(source.into()));
        }
        let events = match args {
            [s] => s.as_str(),
            _ => None,
        }
        .ok_or_else(|| DataError::BadArguments("expected trade history".into()))?;
        Ok(snapshot(&Game::replay(events)))
    }
}
exact_logic_abi::export!(Market, Market, stateless);

/// Rust adapter for the next UI. Only expose Session::visible() to chart renderers.
pub fn open_timeline(
    data: &[u8],
    checkpoint: Option<&[u8]>,
) -> Result<game::timeline::Session, game::timeline::Error> {
    use game::timeline::{Episode, Session};
    let episode = Episode::from_json(data)?;
    match checkpoint {
        Some(bytes) => Session::restore(episode, bytes),
        None => Session::start(episode),
    }
}

/// Accept only the pinned H.10 snapshot in the mobile adapter.
pub fn open_global(
    kr: &[u8],
    us: &[u8],
    fed: &[u8],
    fee_bps: u16,
    checkpoint: Option<&[u8]>,
) -> Result<game::timeline::global::Global, game::timeline::Error> {
    use game::timeline::{Episode, fx::Rates, global::Global};
    let session = Global::start(
        Episode::from_json(kr)?,
        Episode::from_json(us)?,
        &Rates::federal_reserve(fed)?,
        fee_bps,
    )?;
    match checkpoint {
        Some(bytes) => session.resume(bytes),
        None => Ok(session),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn korean_currency() {
        assert_eq!(won(0), "0원");
        assert_eq!(won(-1200000), "-1,200,000원");
    }
    #[test]
    fn resource_accepts_only_a_trade_log() {
        assert!(Market.query("portfolio", &[]).is_err());
        assert!(Market.query("portfolio", &[Value::str("a0b1c2")]).is_ok());
    }
}
