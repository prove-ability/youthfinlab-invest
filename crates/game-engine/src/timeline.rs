//! Deterministic daily-close simulator. No clock, network, random numbers or floats.
pub mod fx;
pub mod global;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub const MAX_COMMANDS: usize = 8192;
const MAX: i64 = 1_000_000_000_000_000;
const VERSION: u8 = 1;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Format,
    Rights,
    Calendar,
    Market,
    Event,
    Funds,
    Holdings,
    Quantity,
    Symbol,
    Delisted,
    Finished,
    Limit,
    Overflow,
    Corrupt,
    WrongEpisode,
    Incomplete,
    RateUnavailable,
    Closed,
}
type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Currency {
    KRW,
    USD,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rights {
    pub source: String,
    pub evidence: String,
    pub attribution: String,
    pub commercial: bool,
    pub redistribution: bool,
    pub offline: bool,
    pub simulation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Bar {
    pub open: i64,
    pub high: i64,
    pub low: i64,
    pub close: i64,
    pub volume: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub enum Action {
    Dividend { per_share: i64 },
    Split { new: i64, old: i64 },
    Delist { payout: i64 },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Quote {
    pub bar: Option<Bar>,
    pub action: Option<Action>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Day {
    pub date: u32,
    pub news: Vec<String>,
    pub quotes: Vec<Quote>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Episode {
    pub id: String,
    pub currency: Currency,
    pub capital: i64,
    pub symbols: Vec<String>,
    pub rights: Rights,
    pub adjusted: bool,
    pub days: Vec<Day>,
}

fn date_ok(date: u32) -> bool {
    let (y, m, d) = (date / 10000, date / 100 % 100, date % 100);
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let last = match m {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    };
    (1800..=9999).contains(&y) && d > 0 && d <= last
}

impl Episode {
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > 16 * 1024 * 1024 {
            return Err(Error::Limit);
        }
        let value: Self = serde_json::from_slice(bytes).map_err(|_| Error::Format)?;
        value.validate()?;
        Ok(value)
    }

    fn validate(&self) -> Result<()> {
        let r = &self.rights;
        if !(r.commercial && r.redistribution && r.offline && r.simulation)
            || [&r.source, &r.evidence, &r.attribution]
                .iter()
                .any(|v| v.trim().is_empty())
        {
            return Err(Error::Rights);
        }
        if self.id.trim().is_empty()
            || !(1..=MAX).contains(&self.capital)
            || !(1..=128).contains(&self.symbols.len())
            || self.symbols.iter().collect::<BTreeSet<_>>().len() != self.symbols.len()
            || self.symbols.iter().any(|s| {
                s.is_empty()
                    || s.len() > 32
                    || !s
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b".-".contains(&b))
            })
        {
            return Err(Error::Market);
        }
        if !(2..=4096).contains(&self.days.len()) {
            return Err(Error::Calendar);
        }
        let mut last = 0;
        let mut dead = vec![false; self.symbols.len()];
        for day in &self.days {
            if !date_ok(day.date) || day.date <= last {
                return Err(Error::Calendar);
            }
            if day.quotes.len() != dead.len() {
                return Err(Error::Market);
            }
            for (q, gone) in day.quotes.iter().zip(&mut dead) {
                if q.action.is_some() && (last == 0 || *gone || self.adjusted) {
                    return Err(Error::Event);
                }
                match q.action {
                    Some(Action::Dividend { per_share }) if !(1..=MAX).contains(&per_share) => {
                        return Err(Error::Event);
                    }
                    Some(Action::Split { new, old })
                        if !(1..=1_000_000).contains(&new) || !(1..=1_000_000).contains(&old) =>
                    {
                        return Err(Error::Event);
                    }
                    Some(Action::Delist { payout }) => {
                        if !(0..=MAX).contains(&payout) {
                            return Err(Error::Event);
                        }
                        *gone = true;
                    }
                    _ => (),
                }
                match &q.bar {
                    None if *gone => (),
                    Some(b)
                        if !*gone
                            && b.low > 0
                            && b.high <= MAX
                            && b.low <= b.open.min(b.close)
                            && b.high >= b.open.max(b.close) => {}
                    _ => return Err(Error::Market),
                }
            }
            last = day.date;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub enum Command {
    Buy { symbol: usize, qty: i64 },
    Sell { symbol: usize, qty: i64 },
    Next,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Position {
    pub qty: i64,
    pub basis: i64,
}
impl Position {
    pub fn average(&self) -> Option<i64> {
        (self.qty > 0).then(|| self.basis / self.qty)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub cash: i64,
    pub assets: i64,
    pub realized: i64,
    pub unrealized: i64,
    pub dividends: i64,
    pub return_bps: i64,
    pub max_drawdown_bps: i64,
    pub trades: usize,
}
#[derive(Clone)]
struct Account {
    cash: i64,
    positions: Vec<Position>,
    realized: i64,
    dividends: i64,
    peak: i64,
    drawdown: i64,
    trades: usize,
}
fn bounded(x: i128) -> Result<i64> {
    if x.abs() > i128::from(MAX) {
        Err(Error::Overflow)
    } else {
        Ok(x as i64)
    }
}
fn mul(a: i64, b: i64) -> Result<i64> {
    bounded(i128::from(a) * i128::from(b))
}
fn ratio(a: i64, b: i64, d: i64) -> Result<i64> {
    bounded(i128::from(a) * i128::from(b) / i128::from(d))
}
fn total(a: i64, b: i64) -> Result<i64> {
    bounded(i128::from(a) + i128::from(b))
}

impl Account {
    fn trade(&mut self, cmd: Command, day: &Day) -> Result<()> {
        match cmd {
            Command::Next => return Err(Error::Format),
            Command::Buy { symbol, qty } | Command::Sell { symbol, qty } => {
                if !(1..=MAX).contains(&qty) {
                    return Err(Error::Quantity);
                }
                let price = day
                    .quotes
                    .get(symbol)
                    .ok_or(Error::Symbol)?
                    .bar
                    .as_ref()
                    .ok_or(Error::Delisted)?
                    .close;
                if matches!(cmd, Command::Buy { .. }) {
                    let cost = mul(qty, price)?;
                    if cost > self.cash {
                        return Err(Error::Funds);
                    }
                    let p = &mut self.positions[symbol];
                    p.qty = total(p.qty, qty)?;
                    p.basis = total(p.basis, cost)?;
                    self.cash -= cost;
                } else {
                    self.sale(symbol, qty, price)?;
                }
                self.trades += 1;
            }
        }
        Ok(())
    }

    fn sale(&mut self, i: usize, qty: i64, price: i64) -> Result<()> {
        let p = &mut self.positions[i];
        if qty > p.qty {
            return Err(Error::Holdings);
        }
        let cost = ratio(p.basis, qty, p.qty)?;
        let proceeds = mul(qty, price)?;
        p.qty -= qty;
        p.basis -= cost;
        self.cash = total(self.cash, proceeds)?;
        self.realized = total(self.realized, proceeds - cost)?;
        Ok(())
    }
    fn advance(&mut self, day: &Day) -> Result<()> {
        for (i, q) in day.quotes.iter().enumerate() {
            let p = &mut self.positions[i];
            let qty = p.qty;
            if qty == 0 {
                continue;
            }
            match q.action {
                None => (),
                Some(Action::Dividend { per_share }) => {
                    let amount = mul(qty, per_share)?;
                    self.cash = total(self.cash, amount)?;
                    self.dividends = total(self.dividends, amount)?;
                }
                Some(Action::Delist { payout }) => self.sale(i, qty, payout)?,
                Some(Action::Split { new, old }) => {
                    let units = i128::from(qty) * i128::from(new);
                    let remainder = (units % i128::from(old)) as i64;
                    p.qty = bounded(units / i128::from(old))?;
                    let removed = bounded(i128::from(p.basis) * i128::from(remainder) / units)?;
                    p.basis -= removed;
                    let payout = ratio(q.bar.as_ref().ok_or(Error::Event)?.close, remainder, old)?;
                    self.cash = total(self.cash, payout)?;
                    self.realized = total(self.realized, payout - removed)?;
                }
            }
        }
        Ok(())
    }
    fn equity(&self, day: &Day) -> Result<i64> {
        self.positions
            .iter()
            .zip(&day.quotes)
            .try_fold(self.cash, |v, (p, q)| {
                total(v, mul(p.qty, q.bar.as_ref().map_or(0, |b| b.close))?)
            })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Log {
    version: u8,
    episode: [u8; 32],
    commands: Vec<Command>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    log: Log,
    digest: [u8; 32],
}
fn digest<T: Serialize>(v: &T) -> Result<[u8; 32]> {
    Ok(Sha256::digest(serde_json::to_vec(v).map_err(|_| Error::Format)?).into())
}

pub struct Session {
    episode: Episode,
    day: usize,
    account: Account,
    log: Log,
    report: Report,
}

impl Session {
    pub fn start(episode: Episode) -> Result<Self> {
        episode.validate()?;
        let cash = episode.capital;
        let positions = vec![Position::default(); episode.symbols.len()];
        let log = Log {
            version: VERSION,
            episode: digest(&episode)?,
            commands: Vec::new(),
        };
        Ok(Self {
            episode,
            day: 0,
            log,
            account: Account {
                cash,
                positions,
                realized: 0,
                dividends: 0,
                peak: cash,
                drawdown: 0,
                trades: 0,
            },
            report: Report {
                cash,
                assets: cash,
                realized: 0,
                unrealized: 0,
                dividends: 0,
                return_bps: 0,
                max_drawdown_bps: 0,
                trades: 0,
            },
        })
    }
    pub fn visible(&self) -> &[Day] {
        &self.episode.days[..=self.day]
    }
    pub fn symbols(&self) -> &[String] {
        &self.episode.symbols
    }
    pub fn currency(&self) -> Currency {
        self.episode.currency
    }
    pub fn attribution(&self) -> &str {
        &self.episode.rights.attribution
    }
    pub fn positions(&self) -> &[Position] {
        &self.account.positions
    }
    pub fn report(&self) -> &Report {
        &self.report
    }
    pub fn finished(&self) -> bool {
        self.day + 1 == self.episode.days.len()
    }
    pub fn apply(&mut self, cmd: Command) -> Result<()> {
        if self.finished() {
            return Err(Error::Finished);
        }
        let mut day = self.day;
        let mut a = self.account.clone();
        // Reserve a slot for each remaining close so a busy session can always finish.
        if self.log.commands.len() + self.episode.days.len() - 1 - day >= MAX_COMMANDS
            && cmd != Command::Next
        {
            return Err(Error::Limit);
        }
        match cmd {
            Command::Next => {
                day += 1;
                a.advance(&self.episode.days[day])?;
            }
            _ => a.trade(cmd, &self.episode.days[day])?,
        }
        let assets = a.equity(&self.episode.days[day])?;
        a.peak = a.peak.max(assets);
        a.drawdown = a.drawdown.max(ratio(a.peak - assets, 10000, a.peak)?);
        let basis = a.positions.iter().try_fold(0, |v, p| total(v, p.basis))?;
        let return_bps = ratio(assets - self.episode.capital, 10000, self.episode.capital)?;
        self.report = Report {
            assets,
            cash: a.cash,
            realized: a.realized,
            unrealized: assets - a.cash - basis,
            dividends: a.dividends,
            return_bps,
            max_drawdown_bps: a.drawdown,
            trades: a.trades,
        };
        self.account = a;
        self.day = day;
        self.log.commands.push(cmd);
        Ok(())
    }
    pub fn save(&self) -> Result<Vec<u8>> {
        let log = Log {
            version: VERSION,
            episode: self.log.episode,
            commands: self.log.commands.clone(),
        };
        serde_json::to_vec(&Save {
            digest: digest(&log)?,
            log,
        })
        .map_err(|_| Error::Format)
    }
    pub fn restore(episode: Episode, bytes: &[u8]) -> Result<Self> {
        if bytes.len() > 1024 * 1024 {
            return Err(Error::Limit);
        }
        let Save {
            log,
            digest: checksum,
        } = serde_json::from_slice(bytes).map_err(|_| Error::Format)?;
        if log.commands.len() > MAX_COMMANDS {
            return Err(Error::Limit);
        }
        if log.version != VERSION || checksum != digest(&log)? {
            return Err(Error::Corrupt);
        }
        let mut game = Self::start(episode)?;
        if game.log.episode != log.episode {
            return Err(Error::WrongEpisode);
        }
        for cmd in log.commands {
            game.apply(cmd)?;
        }
        Ok(game)
    }
}

/// Two invented companies, six trading sessions. All amounts are in won or US cents.
pub fn practice(currency: Currency) -> Episode {
    let scale = if currency == Currency::KRW { 100 } else { 10 };
    let days = [
        (20240307, 100, 100, "두 기업이 신제품 계획을 발표했습니다."),
        (
            20240308,
            110,
            90,
            "첫 번째 기업이 현금 배당을 지급했습니다.",
        ),
        (
            20240311,
            55,
            85,
            "첫 번째 기업이 주식을 2대 1로 분할했습니다.",
        ),
        (20240312, 60, 70, "두 번째 기업이 영업 중단을 발표했습니다."),
        (
            20240313,
            50,
            0,
            "두 번째 기업의 상장폐지 정산이 끝났습니다.",
        ),
        (
            20240314,
            65,
            0,
            "거래가 종료됐습니다. 투자 결과를 확인하세요.",
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (date, a, b, news))| {
        let quote = |price: i64, action| {
            let close = price * scale;
            Quote {
                bar: (close > 0).then_some(Bar {
                    open: close,
                    high: close,
                    low: close,
                    close,
                    volume: 10000,
                }),
                action,
            }
        };
        Day {
            date,
            news: vec![news.into()],
            quotes: vec![
                quote(
                    a,
                    match i {
                        1 => Some(Action::Dividend {
                            per_share: 2 * scale,
                        }),
                        2 => Some(Action::Split { new: 2, old: 1 }),
                        _ => None,
                    },
                ),
                quote(b, (i == 4).then_some(Action::Delist { payout: 20 * scale })),
            ],
        }
    })
    .collect();
    Episode {
        id: "practice-v1".into(),
        currency,
        capital: 1000 * scale,
        symbols: vec!["LAB-A".into(), "LAB-B".into()],
        adjusted: false,
        rights: Rights {
            source: "YouthFinLab".into(),
            evidence: "Original fictional practice data".into(),
            attribution: "YouthFinLab · 가상 연습 데이터".into(),
            commercial: true,
            redistribution: true,
            offline: true,
            simulation: true,
        },
        days,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gregorian_boundaries() {
        for d in [20000229, 20240229, 20241231] {
            assert!(date_ok(d))
        }
        for d in [19000229, 20230229, 20240431, 20240001, 20241200, 20241301] {
            assert!(!date_ok(d))
        }
    }
    #[test]
    fn intermediate_products_do_not_wrap() {
        assert_eq!(ratio(MAX, MAX, MAX), Ok(MAX));
        assert_eq!(mul(MAX, 2), Err(Error::Overflow));
        assert_eq!(total(-MAX, -1), Err(Error::Overflow));
    }
    #[test]
    fn basis_remainder_is_realized_on_last_sale() {
        let mut a = Account {
            cash: 0,
            positions: vec![Position { qty: 3, basis: 101 }],
            realized: 0,
            dividends: 0,
            peak: 101,
            drawdown: 0,
            trades: 0,
        };
        for _ in 0..3 {
            a.sale(0, 1, 40).unwrap();
        }
        assert_eq!((a.realized, a.cash, a.positions[0].basis), (19, 120, 0));
    }

    fn fabricated(version: u8, commands: Vec<Command>) -> Error {
        let e = practice(Currency::KRW);
        let log = Log {
            version,
            commands,
            episode: digest(&e).unwrap(),
        };
        let save = Save {
            digest: digest(&log).unwrap(),
            log,
        };
        Session::restore(e, &serde_json::to_vec(&save).unwrap())
            .err()
            .unwrap()
    }
    #[test]
    fn checksum_cannot_authorize_illegal_orders() {
        assert_eq!(
            fabricated(VERSION, vec![Command::Sell { symbol: 0, qty: 1 }]),
            Error::Holdings
        );
        assert_eq!(
            fabricated(
                VERSION,
                vec![Command::Buy {
                    symbol: 0,
                    qty: 999
                }]
            ),
            Error::Funds
        );
    }
    #[test]
    fn replay_requires_version_and_terminal_boundary() {
        assert_eq!(fabricated(VERSION + 1, vec![]), Error::Corrupt);
        assert_eq!(fabricated(VERSION, vec![Command::Next; 6]), Error::Finished);
        assert_eq!(
            fabricated(VERSION, vec![Command::Next; MAX_COMMANDS + 1]),
            Error::Limit
        );
    }
}
