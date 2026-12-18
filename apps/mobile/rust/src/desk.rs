//! Mobile episode compiled from Phase 2.1. Source: Federal Reserve Board H.10, NY noon.
// Only the observation window used in the demo, never the full input archive.
use crate::game::timeline::{
    fx::{Fix, Rates},
    global::{Global, Order},
    *,
};
pub const OBS: [(u32, u32); 19] = [
    (20240216, 13349600),
    (20240220, 13372500),
    (20240221, 13349500),
    (20240222, 13287100),
    (20240223, 13287100),
    (20240226, 13308600),
    (20240227, 13308600),
    (20240228, 13360200),
    (20240229, 13361900),
    (20240301, 13348000),
    (20240304, 13312900),
    (20240305, 13365100),
    (20240306, 13339900),
    (20240307, 13243000),
    (20240308, 13192800),
    (20240311, 13125500),
    (20240312, 13108200),
    (20240313, 13146700),
    (20240314, 13182000),
];
pub const FEE: u16 = 10;
pub fn session() -> Global {
    let rates = Rates::new(OBS.map(|(date, rate)| Fix { date, rate }).into()).unwrap();
    Global::start(
        practice(Currency::KRW),
        practice(Currency::USD),
        &rates,
        FEE,
    )
    .unwrap()
}
pub fn instruction(g: &Global, c: u8, qty: i64) -> Result<Order, Error> {
    if !(1..=9).contains(&qty) {
        return Err(Error::Quantity);
    }
    let market = g.current().market;
    let symbol = usize::from(matches!(c, b'b' | b'B'));
    Ok(match c {
        b'a' | b'b' => Order::Buy {
            market,
            symbol,
            qty,
            auto_fx: true,
        },
        b'A' | b'B' => Order::Sell {
            market,
            symbol,
            qty,
        },
        b'x' => Order::BuyUsd(qty * 100),
        b'X' => Order::SellUsd(qty * 100),
        b'n' if qty == 1 => Order::Next,
        _ => return Err(Error::Format),
    })
}
pub fn replay(log: &str) -> Result<Global, Error> {
    if log.len() > 512 || !log.len().is_multiple_of(2) {
        return Err(Error::Format);
    }
    let mut g = session();
    for pair in log.as_bytes().as_chunks::<2>().0 {
        let order = instruction(&g, pair[0], i64::from(pair[1]) - 48)?;
        g.apply(order)?;
    }
    Ok(g)
}
pub fn tape() -> String {
    let mut g = session();
    let mut rows = Vec::new();
    let mut news = Vec::new();
    let mut cues = Vec::new();
    let mut stamps = Vec::new();
    let mut rates = Vec::new();
    loop {
        let c = g.current();
        let d = g.visible(c.market).last().unwrap();
        let mut div = 0;
        let mut split = 1;
        let mut payout = -1;

        for (i, q) in d.quotes.iter().enumerate() {
            match q.action {
                Some(Action::Dividend { per_share }) if i == 0 => {
                    div = per_share;
                }
                Some(Action::Split { new, old: 1 }) if i == 0 => {
                    split = new;
                }
                Some(Action::Delist { payout: n }) if i == 1 => {
                    payout = n;
                }
                None => (),
                _ => panic!("update the mobile event schema"),
            }
        }
        let quote = |i: usize| d.quotes[i].bar.as_ref().map_or(0, |b| b.close);
        let index = OBS
            .iter()
            .position(|&(date, _)| date == c.fix.date)
            .unwrap()
            - 12;
        rows.push([
            i64::from(c.fix.rate),
            quote(0),
            quote(1),
            div,
            split,
            payout,
            index as i64,
        ]);
        let (cue, story, stamp, label) = labels(&g);
        cues.push(cue);
        news.push(story);
        stamps.push(stamp);
        rates.push(label);
        assert_eq!(c.market == Currency::USD, rows.len().is_multiple_of(2));
        if g.finished() {
            break;
        }
        g.apply(Order::Next).unwrap();
    }
    let seed = practice(Currency::KRW).capital;
    format!(
        "const seedWon={seed}, feeBps={FEE}, tape={rows:?}, headlinesFx={news:?}, cues={cues:?}, stamps={stamps:?}, rateLabels={rates:?};"
    )
}
pub fn labels(g: &Global) -> (&'static str, String, String, String) {
    let c = g.current();
    let d = g.visible(c.market).last().unwrap();
    let us = c.market == Currency::USD;
    let (event, story) = match (d.date, us) {
        (20240308, _) => (
            "dividend",
            if us {
                "오로라 모터스가 주당 20센트를 지급했어요."
            } else {
                "새싹테크가 주당 200원을 지급했어요."
            },
        ),
        (20240311, _) => (
            "split",
            if us {
                "오로라 모터스가 1주를 2주로 분할했어요."
            } else {
                "새싹테크가 1주를 2주로 분할했어요."
            },
        ),
        (20240312, _) => (
            "warning",
            if us {
                "웨스트 항공이 운항 중단을 발표했어요."
            } else {
                "든든산업이 영업 중단을 발표했어요."
            },
        ),
        (20240313, _) => (
            "delist",
            if us {
                "웨스트 항공 보유분을 주당 2달러로 정산했어요."
            } else {
                "든든산업 보유분을 주당 2,000원으로 정산했어요."
            },
        ),
        (20240314, false) => (
            "close",
            "한국장이 마감됐어요. 미국장 마감 후 최종 자산을 확인하세요.",
        ),
        (20240314, true) => ("finish", "두 시장의 거래가 모두 끝났어요."),
        _ => ("open", "두 기업이 신제품 계획을 발표했어요."),
    };
    let stamp = format!(
        "{}월 {}일  ·  {}",
        c.date / 100 % 100,
        c.date % 100,
        if us { "미국" } else { "한국" }
    );
    let label = format!(
        "{},{:03}.{:02}  ·  {}.{:02} 기준",
        c.fix.rate / 10000000,
        c.fix.rate / 10000 % 1000,
        c.fix.rate % 10000 / 100,
        c.fix.date / 100 % 100,
        c.fix.date % 100
    );
    (event, story.into(), stamp, label)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_receipts() {
        for log in ["x", "a0", "a?", "s1", "A1", "n2", "X1", "가", "x1n1A1"] {
            assert!(replay(log).is_err(), "{log}")
        }
        assert!(replay(&"n1".repeat(12)).is_err());
    }
    #[test]
    fn confirmation_can_resume_after_split() {
        let a = replay("a2n1a3n1n1n1n1").unwrap();
        let b = session().resume(&a.save().unwrap()).unwrap();
        assert_eq!(b.report(), a.report());
        assert_eq!(b.positions(Currency::USD)[0].qty, 6);
        assert_eq!(b.positions(Currency::KRW)[0].qty, 4);
    }
}
