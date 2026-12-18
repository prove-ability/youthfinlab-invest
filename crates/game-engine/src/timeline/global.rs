//! Two independent exchange calendars, one KRW-funded account.
use super::{
    fx::{Fix, Rates, conversion, value},
    *,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Order {
    BuyUsd(i64),
    SellUsd(i64),
    Buy {
        market: Currency,
        symbol: usize,
        qty: i64,
        auto_fx: bool,
    },
    Sell {
        market: Currency,
        symbol: usize,
        qty: i64,
    },
    Next,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub won: i64,
    pub cents: i64,
    pub assets: i64,
    pub usd_equity_cents: i64,
    pub kr_stock: i64,
    pub us_stock: i64,
    pub dividends: i64,
    pub fx_gain: i64,
    pub fees: i64,
    pub rounding_loss: i64,
    pub return_bps: i64,
    pub drawdown_bps: i64,
    pub trades: usize,
    pub conversions: usize,
}
#[derive(Clone, Copy, Serialize, Debug, PartialEq, Eq)]
pub struct Close {
    pub date: u32,
    pub market: Currency,
    pub fix: Fix,
}
#[derive(Clone)]
struct Wallet {
    books: [Account; 2],
    seen: [usize; 2],
    report: Summary,
    peak: i64,
}
fn index(m: Currency) -> usize {
    usize::from(m == Currency::USD)
}
impl Wallet {
    fn exchange(&mut self, cents: i64, buy: bool, fix: Fix, bps: u16) -> Result<()> {
        let (amount, fee) = conversion(cents, fix.rate, bps, buy)?;
        let previous = value(self.report.usd_equity_cents, fix.rate)?;
        let [kr, us] = &mut self.books;
        if buy {
            if amount > kr.cash {
                return Err(Error::Funds);
            }
            kr.cash -= amount;
            us.cash = total(us.cash, cents)?;
        } else {
            if cents > us.cash {
                return Err(Error::Funds);
            }
            kr.cash = total(kr.cash, amount)?;
            us.cash -= cents;
        }
        let delta = if buy { cents } else { -cents };
        let diff = value(total(self.report.usd_equity_cents, delta)?, fix.rate)? - previous;
        let cost = if buy { amount } else { -amount };
        self.report.rounding_loss = total(self.report.rounding_loss, cost - fee - diff)?;
        self.report.fees = total(self.report.fees, fee)?;
        self.report.conversions += 1;
        Ok(())
    }
    fn equity(&self, markets: &[Episode; 2], i: usize) -> Result<i64> {
        if self.seen[i] == 0 {
            return Ok(self.books[i].cash);
        }
        self.books[i].equity(&markets[i].days[self.seen[i] - 1])
    }
    fn advance(&mut self, markets: &[Episode; 2], old: Fix, next: Close) -> Result<()> {
        let i = index(next.market);
        let before = self.equity(markets, i)?;
        let cents = self.report.usd_equity_cents;
        let movement = value(cents, next.fix.rate)? - value(cents, old.rate)?;
        self.report.fx_gain = total(self.report.fx_gain, movement)?;
        let prior = self.books[i].dividends;
        self.books[i].advance(&markets[i].days[self.seen[i]])?;
        self.seen[i] += 1;
        let after = self.equity(markets, i)?;
        let income = self.books[i].dividends - prior;
        let r = &mut self.report;
        if i == 0 {
            r.kr_stock = total(r.kr_stock, after - before - income)?;
            r.dividends = total(r.dividends, income)?;
        } else {
            let div = value(income, next.fix.rate)?;
            let change = value(after, next.fix.rate)? - value(before, next.fix.rate)?;
            r.us_stock = total(r.us_stock, change - div)?;
            r.dividends = total(r.dividends, div)?;
        }
        Ok(())
    }
    fn mark(&mut self, markets: &[Episode; 2], fix: Fix) -> Result<()> {
        let cents = self.equity(markets, 1)?;
        let assets = total(self.equity(markets, 0)?, value(cents, fix.rate)?)?;
        let r = &mut self.report;
        r.usd_equity_cents = cents;
        r.assets = assets;
        r.won = self.books[0].cash;
        r.cents = self.books[1].cash;
        r.trades = self.books[0].trades + self.books[1].trades;
        let capital = markets[0].capital;
        r.return_bps = ratio(assets - capital, 10000, capital)?;
        self.peak = self.peak.max(assets);
        r.drawdown_bps = r
            .drawdown_bps
            .max(ratio(self.peak - assets, 10000, self.peak)?);
        debug_assert_eq!(
            assets - capital,
            r.kr_stock + r.us_stock + r.dividends + r.fx_gain - r.fees - r.rounding_loss
        );
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Replay {
    version: u8,
    scenario: [u8; 32],
    orders: Vec<Order>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    log: Replay,
    checksum: [u8; 32],
}

pub struct Global {
    markets: [Episode; 2],
    schedule: Vec<Close>,
    cursor: usize,
    wallet: Wallet,
    bps: u16,
    log: Replay,
}
impl Global {
    /// Only the Korean episode funds the portfolio. USD starts at zero.
    pub fn start(kr: Episode, us: Episode, rates: &Rates, bps: u16) -> Result<Self> {
        kr.validate()?;
        us.validate()?;
        if kr.currency != Currency::KRW || us.currency != Currency::USD || bps > 1000 {
            return Err(Error::Market);
        }
        let capital = kr.capital;
        let markets = [kr, us];
        let mut schedule = Vec::new();
        for e in &markets {
            for d in &e.days {
                schedule.push(Close {
                    date: d.date,
                    market: e.currency,
                    fix: rates.at(d.date, e.currency)?,
                });
            }
        }
        schedule.sort_by_key(|s| (s.date, index(s.market)));
        let scenario = digest(&(&markets, &schedule, bps))?;
        let books = std::array::from_fn(|i| Account {
            cash: if i == 0 { capital } else { 0 },
            positions: vec![Position::default(); markets[i].symbols.len()],
            realized: 0,
            dividends: 0,
            peak: capital,
            drawdown: 0,
            trades: 0,
        });
        let mut wallet = Wallet {
            books,
            seen: [0; 2],
            peak: capital,
            report: Summary::default(),
        };
        wallet.advance(&markets, schedule[0].fix, schedule[0])?;
        wallet.mark(&markets, schedule[0].fix)?;
        Ok(Self {
            markets,
            schedule,
            cursor: 0,
            wallet,
            bps,
            log: Replay {
                version: 1,
                scenario,
                orders: Vec::new(),
            },
        })
    }
    pub fn current(&self) -> Close {
        self.schedule[self.cursor]
    }
    pub fn history(&self) -> &[Close] {
        &self.schedule[..=self.cursor]
    }
    pub fn visible(&self, m: Currency) -> &[Day] {
        let i = index(m);
        &self.markets[i].days[..self.wallet.seen[i]]
    }
    pub fn positions(&self, m: Currency) -> &[Position] {
        &self.wallet.books[index(m)].positions
    }
    pub fn report(&self) -> Summary {
        self.wallet.report
    }
    pub fn finished(&self) -> bool {
        self.cursor + 1 == self.schedule.len()
    }
    /// Use the exact same execution path for order confirmation. Never preview a future close.
    pub fn preview(&self, order: Order) -> Result<Summary> {
        if order == Order::Next {
            return Err(Error::Closed);
        }
        Ok(self.plan(order)?.0.report)
    }
    fn plan(&self, order: Order) -> Result<(Wallet, usize)> {
        if self.finished() {
            return Err(Error::Finished);
        }
        if order != Order::Next
            && self.log.orders.len() + self.schedule.len() - self.cursor > MAX_COMMANDS
        {
            return Err(Error::Limit);
        }
        let mut w = self.wallet.clone();
        let mut cursor = self.cursor;
        let current = self.current();
        match order {
            Order::Next => {
                cursor += 1;
                w.advance(&self.markets, current.fix, self.schedule[cursor])?;
            }
            Order::BuyUsd(cents) | Order::SellUsd(cents) => w.exchange(
                cents,
                matches!(order, Order::BuyUsd(_)),
                current.fix,
                self.bps,
            )?,
            Order::Buy {
                market,
                symbol,
                qty,
                ..
            }
            | Order::Sell {
                market,
                symbol,
                qty,
            } => {
                if market != current.market {
                    return Err(Error::Closed);
                }
                let i = index(market);
                let day = &self.markets[i].days[w.seen[i] - 1];
                if !(1..=MAX).contains(&qty) {
                    return Err(Error::Quantity);
                }
                let cmd = if let Order::Buy { auto_fx, .. } = order {
                    if auto_fx && market == Currency::USD {
                        let price = day
                            .quotes
                            .get(symbol)
                            .ok_or(Error::Symbol)?
                            .bar
                            .as_ref()
                            .ok_or(Error::Delisted)?
                            .close;
                        let short = mul(price, qty)? - w.books[1].cash;
                        if short > 0 {
                            w.exchange(short, true, current.fix, self.bps)?;
                        }
                    }
                    Command::Buy { symbol, qty }
                } else {
                    Command::Sell { symbol, qty }
                };
                w.books[i].trade(cmd, day)?;
            }
        }
        w.mark(&self.markets, self.schedule[cursor].fix)?;
        Ok((w, cursor))
    }
    pub fn apply(&mut self, order: Order) -> Result<()> {
        let (w, cursor) = self.plan(order)?;
        self.wallet = w;
        self.cursor = cursor;
        self.log.orders.push(order);
        Ok(())
    }
    pub fn save(&self) -> Result<Vec<u8>> {
        let log = Replay {
            version: 1,
            scenario: self.log.scenario,
            orders: self.log.orders.clone(),
        };
        serde_json::to_vec(&Checkpoint {
            checksum: digest(&log)?,
            log,
        })
        .map_err(|_| Error::Format)
    }
    pub fn resume(mut self, bytes: &[u8]) -> Result<Self> {
        if !self.log.orders.is_empty() {
            return Err(Error::Incomplete);
        }
        if bytes.len() > 1024 * 1024 {
            return Err(Error::Limit);
        }
        let Checkpoint { log, checksum } =
            serde_json::from_slice(bytes).map_err(|_| Error::Format)?;
        if log.version != 1 || log.orders.len() > MAX_COMMANDS || digest(&log)? != checksum {
            return Err(Error::Corrupt);
        }
        if log.scenario != self.log.scenario {
            return Err(Error::WrongEpisode);
        }
        for order in log.orders {
            self.apply(order)?;
        }
        Ok(self)
    }
}
