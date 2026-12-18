//! A reproducible KRW/USD simulation over real New York noon observations.
use game_engine::timeline::{
    Currency::*,
    fx::{Rates, SOURCE},
    global::{Global, Order::*},
    *,
};
fn main() -> Result<(), Error> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "data/fed.bin".into());
    let rates = Rates::federal_reserve(&std::fs::read(path).map_err(|_| Error::Format)?)?;
    let mut session = Global::start(practice(KRW), practice(USD), &rates, 10)?;
    println!("{SOURCE} · 실환율 / 가상 종목 / 수수료 0.10%");
    session.apply(Buy {
        market: KRW,
        symbol: 0,
        qty: 2,
        auto_fx: false,
    })?;
    loop {
        let s = session.current();
        if s.date == 20240307 && s.market == USD {
            session.apply(Buy {
                market: USD,
                symbol: 0,
                qty: 3,
                auto_fx: true,
            })?;
        }
        if s.date == 20240312 && s.market == USD {
            session.apply(Sell {
                market: USD,
                symbol: 0,
                qty: 2,
            })?;
            session.apply(SellUsd(1000))?;
        }
        let r = session.report();
        println!(
            "{} {:?}  {}  {}.{:04} KRW/USD   {}원 + {}센트   총 {}원",
            s.date,
            s.market,
            s.fix.date,
            s.fix.rate / 10000,
            s.fix.rate % 10000,
            r.won,
            r.cents,
            r.assets
        );
        if session.finished() {
            break;
        }
        session.apply(Next)?;
    }
    println!("{:?}", session.report());
    Ok(())
}
