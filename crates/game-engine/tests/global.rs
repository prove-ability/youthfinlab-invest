use game_engine::timeline::{
    Currency::*,
    fx::{Fix, Rates},
    global::{
        Global,
        Order::{self, *},
    },
    *,
};
fn rates() -> Rates {
    Rates::new(
        [
            (20240306, 1300),
            (20240307, 1400),
            (20240308, 1200),
            (20240311, 1000),
            (20240312, 1100),
            (20240313, 1500),
            (20240314, 1250),
        ]
        .into_iter()
        .map(|(date, n)| Fix {
            date,
            rate: n * 10000,
        })
        .collect(),
    )
    .unwrap()
}
fn start(bps: u16) -> Global {
    Global::start(practice(KRW), practice(USD), &rates(), bps).unwrap()
}
fn buy(qty: i64, auto_fx: bool) -> Order {
    Buy {
        market: USD,
        symbol: 0,
        qty,
        auto_fx,
    }
}
fn fail(g: &mut Global, order: Order, err: Error) {
    let old = (
        g.report(),
        g.save().unwrap(),
        g.current(),
        g.positions(USD).to_vec(),
    );
    assert_eq!(g.apply(order), Err(err));
    assert_eq!(
        old,
        (
            g.report(),
            g.save().unwrap(),
            g.current(),
            g.positions(USD).to_vec()
        )
    );
}
fn reconcile(g: &Global) {
    let s = g.report();
    assert_eq!(
        s.assets - 100000,
        s.kr_stock + s.us_stock + s.dividends + s.fx_gain - s.fees - s.rounding_loss
    );
    assert!(s.won >= 0 && s.cents >= 0 && s.rounding_loss >= 0);
    assert!(
        g.positions(USD)
            .iter()
            .chain(g.positions(KRW))
            .all(|p| p.qty >= 0)
    );
}

#[test]
fn opening_seoul_precedes_new_york() {
    let mut g = start(0);
    assert_eq!(g.current().fix.date, 20240306);
    assert!(g.visible(USD).is_empty());
    assert_eq!(g.report().assets, 100000);
    assert_eq!(g.report().cents, 0);
    fail(&mut g, buy(1, true), Error::Closed);
    g.apply(Next).unwrap();
    assert_eq!(g.current().fix.date, 20240307);
    assert_eq!(g.visible(USD).len(), 1);
    assert_eq!(g.history().len(), 2);
    fail(
        &mut g,
        Sell {
            market: KRW,
            symbol: 0,
            qty: 1,
        },
        Error::Closed,
    );
}
#[test]
fn won_profit_can_be_negative_while_stock_rises() {
    let mut g = start(0);
    g.apply(Next).unwrap();
    g.apply(buy(5, true)).unwrap();
    assert_eq!(g.report().won, 30000);
    g.apply(Next).unwrap();
    g.apply(Next).unwrap();
    let r = g.report();
    assert_eq!(r.fx_gain, -10000);
    assert_eq!(r.us_stock, 6000);
    assert_eq!(r.dividends, 1200);
    assert_eq!(r.assets, 97200);
    assert_eq!(r.return_bps, -280);
    assert_eq!(r.drawdown_bps, 280);
    reconcile(&g);
}
#[test]
fn dollar_cash_also_moves() {
    let mut g = start(0);
    g.apply(BuyUsd(1000)).unwrap();
    g.apply(Next).unwrap();
    assert_eq!(g.report().fx_gain, 1000);
    g.apply(SellUsd(1000)).unwrap();
    while !g.finished() {
        g.apply(Next).unwrap();
    }
    assert_eq!(g.report().won, 101000);
    assert_eq!(g.report().cents, 0);
    assert_eq!(g.report().fx_gain, 1000);
    reconcile(&g);
}
#[test]
fn automatic_exchange_covers_only_the_shortfall() {
    let mut g = start(10);
    g.apply(BuyUsd(500)).unwrap();
    g.apply(Next).unwrap();
    fail(&mut g, buy(1, false), Error::Funds);
    g.apply(buy(1, true)).unwrap();
    let r = g.report();
    assert_eq!((r.won, r.cents, r.fees, r.conversions), (86486, 0, 14, 2));
    g.apply(Sell {
        market: USD,
        symbol: 0,
        qty: 1,
    })
    .unwrap();
    g.apply(buy(1, true)).unwrap();
    assert_eq!(g.report().conversions, 2);
    reconcile(&g);
}
#[test]
fn rejected_orders_never_leave_an_exchange() {
    let mut g = start(25);
    g.apply(Next).unwrap();
    fail(&mut g, buy(10, true), Error::Funds);
    fail(
        &mut g,
        Buy {
            market: USD,
            symbol: 3,
            qty: 1,
            auto_fx: true,
        },
        Error::Symbol,
    );
    fail(&mut g, buy(0, true), Error::Quantity);
    fail(&mut g, SellUsd(20), Error::Funds);
    fail(&mut g, BuyUsd(i64::MAX), Error::Quantity);
    fail(&mut g, BuyUsd(-10), Error::Quantity);
    assert_eq!(g.report().fees, 0);
}
#[test]
fn independent_holidays_do_not_reopen_closed_markets() {
    let mut kr = practice(KRW);
    kr.days.remove(1);
    let mut us = practice(USD);
    us.days.remove(2);
    let mut g = Global::start(kr, us, &rates(), 0).unwrap();
    g.apply(Next).unwrap();
    g.apply(Next).unwrap();
    assert_eq!((g.current().date, g.current().market), (20240308, USD));
    assert_eq!(g.visible(KRW).len(), 1);
    g.apply(Next).unwrap();
    assert_eq!((g.current().date, g.current().market), (20240311, KRW));
    assert_eq!(g.current().fix.date, 20240308);
    assert_eq!(g.visible(USD).len(), 2);
    fail(&mut g, buy(1, true), Error::Closed);
}
#[test]
fn disallow_missing_or_stale_history() {
    let short = Rates::new(vec![Fix {
        date: 20240306,
        rate: 13000000,
    }])
    .unwrap();
    assert!(matches!(
        Global::start(practice(KRW), practice(USD), &short, 0),
        Err(Error::RateUnavailable)
    ));
    assert!(matches!(
        Global::start(practice(USD), practice(KRW), &rates(), 0),
        Err(Error::Market)
    ));
    assert!(matches!(
        Global::start(practice(KRW), practice(USD), &rates(), 1001),
        Err(Error::Market)
    ));
}
#[test]
fn checkpoint_binds_rates_fees_and_episode() {
    let mut g = start(10);
    g.apply(BuyUsd(2000)).unwrap();
    let bytes = g.save().unwrap();
    assert!(matches!(start(11).resume(&bytes), Err(Error::WrongEpisode)));
    let mut rows = rates().history(20240314, USD).unwrap().to_vec();
    rows[0].rate += 1;
    let other =
        Global::start(practice(KRW), practice(USD), &Rates::new(rows).unwrap(), 10).unwrap();
    assert!(matches!(other.resume(&bytes), Err(Error::WrongEpisode)));
    let mut fake: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    fake["log"]["orders"][0]["BuyUsd"] = 1.into();
    assert!(matches!(
        start(10).resume(&serde_json::to_vec(&fake).unwrap()),
        Err(Error::Corrupt)
    ));
    assert!(matches!(start(10).resume(&bytes[..9]), Err(Error::Format)));
}
#[test]
fn delist_and_split_events_only_apply_to_their_own_market() {
    let mut g = start(0);
    g.apply(Buy {
        market: KRW,
        symbol: 0,
        qty: 1,
        auto_fx: false,
    })
    .unwrap();
    g.apply(Next).unwrap();
    g.apply(Buy {
        market: USD,
        symbol: 1,
        qty: 1,
        auto_fx: true,
    })
    .unwrap();
    while !g.finished() {
        g.apply(Next).unwrap();
        reconcile(&g);
    }
    assert_eq!(g.positions(KRW)[0].qty, 2);
    assert_eq!(g.positions(USD)[1].qty, 0);
    assert_eq!(g.report().cents, 200);
    assert_eq!(g.report().kr_stock, 3000);
    assert_eq!(g.report().dividends, 200);
    fail(&mut g, Next, Error::Finished);
    fail(&mut g, SellUsd(100), Error::Finished);
}
#[test]
fn generated_portfolios_replay_exactly() {
    for seed in 1..=128u64 {
        let mut x = seed;
        let mut g = start(15);
        while !g.finished() {
            for _ in 0..10 {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
                let market = g.current().market;
                let symbol = (x >> 32) as usize % 2;
                let qty = ((x >> 40) % 4) as i64 + 1;
                let order = match x % 4 {
                    0 => BuyUsd(qty * 103),
                    1 => SellUsd(qty * 71),
                    2 => Buy {
                        market,
                        symbol,
                        qty,
                        auto_fx: true,
                    },
                    _ => Sell {
                        market,
                        symbol,
                        qty,
                    },
                };
                let before = g.report();
                if g.apply(order).is_err() {
                    assert_eq!(before, g.report())
                }
                reconcile(&g);
            }
            g.apply(Next).unwrap();
            reconcile(&g);
        }
        let r = start(15).resume(&g.save().unwrap()).unwrap();
        assert_eq!(g.report(), r.report());
    }
}

#[test]
fn preview_matches_execution_but_cannot_look_ahead() {
    let mut g = start(10);
    assert_eq!(g.preview(Next), Err(Error::Closed));
    for order in [BuyUsd(50), SellUsd(10)] {
        let before = g.save().unwrap();
        let preview = g.preview(order).unwrap();
        assert_eq!(before, g.save().unwrap());
        g.apply(order).unwrap();
        assert_eq!(preview, g.report());
    }
    g.apply(Next).unwrap();
    let preview = g.preview(buy(1, true)).unwrap();
    g.apply(buy(1, true)).unwrap();
    assert_eq!(preview, g.report());
}

#[test]
fn repeated_fractional_exchanges_cannot_increase_assets() {
    let fractional = Rates::new(
        rates()
            .history(20240314, USD)
            .unwrap()
            .iter()
            .map(|f| Fix {
                rate: f.rate + 1234,
                ..*f
            })
            .collect(),
    )
    .unwrap();
    let mut g = Global::start(practice(KRW), practice(USD), &fractional, 0).unwrap();
    for cents in 1..=100 {
        let old = g.report().assets;
        g.apply(BuyUsd(cents)).unwrap();
        g.apply(SellUsd(cents)).unwrap();
        assert!(old >= g.report().assets);
        reconcile(&g);
    }
    assert_eq!(g.report().fx_gain, 0);
    assert_eq!(g.report().rounding_loss, 100);
}

#[test]
fn order_limit_leaves_room_for_all_closes() {
    let mut g = start(0);
    for _ in 0..(MAX_COMMANDS - 12) / 2 {
        g.apply(BuyUsd(1)).unwrap();
        g.apply(SellUsd(1)).unwrap();
    }
    g.apply(BuyUsd(1)).unwrap();
    fail(&mut g, BuyUsd(1), Error::Limit);
    while !g.finished() {
        g.apply(Next).unwrap();
    }
    let restored = start(0).resume(&g.save().unwrap()).unwrap();
    assert_eq!(restored.report(), g.report());
}
#[test]
fn first_session_can_be_us_and_us_capital_is_never_credited() {
    let mut kr = practice(KRW);
    kr.days.remove(0);
    kr.days[0].quotes[0].action = None;
    let mut g = Global::start(kr, practice(USD), &rates(), 0).unwrap();
    assert!(g.visible(KRW).is_empty());
    assert_eq!(g.report().won, 100000);
    assert_eq!(g.report().cents, 0);
    g.apply(buy(1, true)).unwrap();
    g.apply(Next).unwrap();
    assert_eq!(g.report().assets, 100000);
}
