use game_engine::timeline::{Command::*, *};

fn buy(qty: i64) -> Command {
    Buy { symbol: 0, qty }
}
fn sell(qty: i64) -> Command {
    Sell { symbol: 0, qty }
}
fn episode() -> Episode {
    let days = [100, 110, 55, 40, 50]
        .into_iter()
        .enumerate()
        .map(|(i, close)| Day {
            date: 20240101 + i as u32,
            news: vec![format!("story {i}")],
            quotes: vec![Quote {
                bar: Some(Bar {
                    open: close,
                    high: close,
                    low: close,
                    close,
                    volume: 100,
                }),
                action: None,
            }],
        })
        .collect();
    Episode {
        id: "synthetic".into(),
        capital: 1000,
        currency: Currency::KRW,
        symbols: vec!["A".into()],
        adjusted: false,
        days,
        rights: Rights {
            source: "internal".into(),
            evidence: "synthetic".into(),
            attribution: "Lab".into(),
            commercial: true,
            redistribution: true,
            simulation: true,
            offline: true,
        },
    }
}
fn run(e: Episode, commands: &[Command]) -> Session {
    let mut s = Session::start(e).unwrap();
    for c in commands {
        s.apply(*c).unwrap();
    }
    s
}
fn reject(s: &mut Session, c: Command, err: Error) {
    let before = (
        s.save().unwrap(),
        s.report().clone(),
        s.positions().to_vec(),
    );
    assert_eq!(s.apply(c), Err(err));
    assert_eq!(
        before,
        (
            s.save().unwrap(),
            s.report().clone(),
            s.positions().to_vec()
        )
    );
}

#[test]
fn invalid_orders_are_atomic() {
    let mut s = run(episode(), &[]);
    for n in [0, -1, i64::MIN, i64::MAX] {
        reject(&mut s, buy(n), Error::Quantity);
        reject(&mut s, sell(n), Error::Quantity);
    }
    reject(&mut s, buy(11), Error::Funds);
    reject(&mut s, sell(1), Error::Holdings);
    reject(
        &mut s,
        Buy {
            symbol: usize::MAX,
            qty: 1,
        },
        Error::Symbol,
    );
    s.apply(buy(10)).unwrap();
    assert_eq!(s.report().cash, 0);
    reject(&mut s, sell(11), Error::Holdings);
}

#[test]
fn weighted_cost_and_partial_sales() {
    let s = run(episode(), &[buy(3), Next, buy(2), sell(2)]);
    assert_eq!(s.positions()[0].average(), Some(104));
    assert_eq!(s.positions()[0].basis, 312);
    assert_eq!(
        s.report(),
        &Report {
            cash: 700,
            assets: 1030,
            realized: 12,
            unrealized: 18,
            dividends: 0,
            return_bps: 300,
            max_drawdown_bps: 0,
            trades: 3
        }
    );
}

#[test]
fn dividends_split_and_delisting_settle_once() {
    let mut e = episode();
    e.days[1].quotes[0].action = Some(Action::Dividend { per_share: 5 });
    e.days[2].quotes[0].action = Some(Action::Split { new: 2, old: 1 });
    e.days[3].quotes[0] = Quote {
        bar: None,
        action: Some(Action::Delist { payout: 40 }),
    };
    e.days[4].quotes[0].bar = None;
    let mut s = run(e.clone(), &[buy(7), Next, Next]);
    assert_eq!(
        s.positions()[0],
        Position {
            qty: 14,
            basis: 700
        }
    );
    assert_eq!(s.report().assets, 1105);
    s = Session::restore(e, &s.save().unwrap()).unwrap();
    s.apply(Next).unwrap();
    reject(&mut s, buy(1), Error::Delisted);
    s.apply(Next).unwrap();
    assert_eq!(
        s.report(),
        &Report {
            cash: 895,
            assets: 895,
            realized: -140,
            unrealized: 0,
            dividends: 35,
            return_bps: -1050,
            max_drawdown_bps: 1900,
            trades: 1
        }
    );
    assert_eq!(s.positions()[0].average(), None);
    reject(&mut s, Next, Error::Finished);
    reject(&mut s, buy(1), Error::Finished);
}

#[test]
fn reverse_split_handles_dust() {
    let mut e = episode();
    e.days[1].quotes[0].action = Some(Action::Split { new: 1, old: 3 });
    let s = run(e.clone(), &[buy(4), Next]);
    assert_eq!(s.positions()[0], Position { qty: 1, basis: 300 });
    assert_eq!(s.report().cash, 636);
    assert_eq!(s.report().realized, -64);
    let s = run(e, &[buy(1), Next]);
    assert_eq!(s.positions()[0], Position::default());
    assert_eq!(s.report().assets, 936);
}

#[test]
fn bankrupt_holding_can_go_to_zero() {
    let mut e = episode();
    e.days.truncate(2);
    e.days[1].quotes[0] = Quote {
        bar: None,
        action: Some(Action::Delist { payout: 0 }),
    };
    let s = run(e, &[buy(10), Next]);
    assert_eq!(s.report().return_bps, -10000);
    assert_eq!(s.report().max_drawdown_bps, 10000);
}

#[test]
fn malformed_market_data_rejected() {
    let changes: [fn(&mut Episode); 9] = [
        |e| e.days[0].date = 20240230,
        |e| e.days[1].date = e.days[0].date,
        |e| e.days[0].quotes[0].bar = None,
        |e| e.days[0].quotes[0].bar.as_mut().unwrap().high = 1,
        |e| e.days[0].quotes.clear(),
        |e| e.days[1].quotes[0].action = Some(Action::Split { new: 1, old: 0 }),
        |e| {
            e.adjusted = true;
            e.days[1].quotes[0].action = Some(Action::Dividend { per_share: 1 });
        },
        |e| {
            e.days[1].quotes[0] = Quote {
                bar: None,
                action: Some(Action::Delist { payout: 1 }),
            }
        },
        |e| e.days[0].quotes[0].action = Some(Action::Dividend { per_share: 2 }),
    ];
    for change in changes {
        let mut e = episode();
        change(&mut e);
        assert!(Session::start(e).is_err());
    }
    assert!(matches!(Episode::from_json(b"{}"), Err(Error::Format)));
}

#[test]
fn missing_rights_fail_closed() {
    let changes: [fn(&mut Rights); 7] = [
        |r| r.commercial = false,
        |r| r.redistribution = false,
        |r| r.offline = false,
        |r| r.simulation = false,
        |r| r.source.clear(),
        |r| r.attribution.clear(),
        |r| r.evidence = " ".into(),
    ];
    for change in changes {
        let mut e = episode();
        change(&mut e.rights);
        assert!(matches!(
            Episode::from_json(&serde_json::to_vec(&e).unwrap()),
            Err(Error::Rights)
        ));
    }
}

#[test]
fn overflow_does_not_advance_day() {
    let mut e = episode();
    e.days[1].quotes[0].action = Some(Action::Dividend {
        per_share: 1_000_000_000_000_000,
    });
    let mut s = run(e, &[buy(3)]);
    reject(&mut s, Next, Error::Overflow);
    assert_eq!(s.visible().len(), 1);
    s.apply(sell(3)).unwrap();
    s.apply(Next).unwrap();
}

#[test]
fn checkpoints_bound_to_content() {
    let s = run(episode(), &[buy(1), Next]);
    let bytes = s.save().unwrap();
    let mut other = episode();
    other.days[4].news.clear();
    assert!(matches!(
        Session::restore(other, &bytes),
        Err(Error::WrongEpisode)
    ));
    let mut v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    v["log"]["commands"][0]["Buy"]["qty"] = 2.into();
    assert!(matches!(
        Session::restore(episode(), &serde_json::to_vec(&v).unwrap()),
        Err(Error::Corrupt)
    ));
    assert!(matches!(
        Session::restore(episode(), &bytes[..5]),
        Err(Error::Format)
    ));
    assert!(matches!(
        Session::restore(episode(), &vec![0; 1048577]),
        Err(Error::Limit)
    ));
}

#[test]
fn command_cap_reserves_remaining_days() {
    let mut s = run(episode(), &[]);
    for _ in 0..(MAX_COMMANDS - 4) / 2 {
        s.apply(buy(1)).unwrap();
        s.apply(sell(1)).unwrap();
    }
    reject(&mut s, buy(1), Error::Limit);
    for _ in 0..4 {
        s.apply(Next).unwrap();
    }
    assert!(
        Session::restore(episode(), &s.save().unwrap())
            .unwrap()
            .finished()
    );
}

#[test]
fn generated_sequences_conserve_equity_and_replay() {
    for seed in 1..=128u64 {
        let mut x = seed;
        let mut s = run(episode(), &[]);
        for i in 1..=80 {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
            let qty = ((x >> 32) % 12) as i64;
            let cmd = if i % 20 == 0 {
                Next
            } else if x >> 63 == 1 {
                buy(qty)
            } else {
                sell(qty)
            };
            let prev = s.report().assets;
            let _ = s.apply(cmd);
            let r = s.report();
            if cmd != Next {
                assert_eq!(prev, r.assets)
            }
            assert_eq!(r.assets - 1000, r.realized + r.unrealized + r.dividends);
            assert!(r.cash >= 0 && s.positions()[0].qty >= 0);
        }
        let replay = Session::restore(episode(), &s.save().unwrap()).unwrap();
        assert_eq!(s.report(), replay.report());
        assert!(replay.finished());
    }
}

#[test]
fn split_and_dividend_cannot_be_applied_twice() {
    let e = practice(Currency::KRW);
    for n in 0..=5 {
        let mut s = run(e.clone(), &[buy(2)]);
        for _ in 0..n {
            s.apply(Next).unwrap();
        }
        let mut replay = Session::restore(e.clone(), &s.save().unwrap()).unwrap();
        while !replay.finished() {
            replay.apply(Next).unwrap();
        }
        assert_eq!(replay.report().dividends, 400);
        assert_eq!(replay.positions()[0].qty, 4);
        assert_eq!(replay.report().assets, 106400);
    }
}

#[test]
fn buyers_after_ex_day_receive_no_dividend() {
    let s = run(practice(Currency::USD), &[Next, buy(1), Next]);
    assert_eq!(s.report().dividends, 0);
    assert_eq!(s.positions()[0].average(), Some(550));
}

#[test]
fn multiple_actions_rollback_together() {
    let mut e = practice(Currency::USD);
    e.days[1].quotes[1].action = Some(Action::Dividend {
        per_share: 1_000_000_000_000_000,
    });
    let mut s = run(e, &[buy(1), Buy { symbol: 1, qty: 2 }]);
    reject(&mut s, Next, Error::Overflow);
    assert_eq!(s.report().dividends, 0);
}

#[test]
fn duplicates_and_unknown_fields_rejected() {
    let mut e = practice(Currency::USD);
    e.symbols[1] = e.symbols[0].clone();
    assert!(matches!(Session::start(e), Err(Error::Market)));
    let mut v = serde_json::to_value(episode()).unwrap();
    v["days"][0]["quotes"][0]["bar"]["unrecognized"] = 42.into();
    assert!(matches!(
        Episode::from_json(&serde_json::to_vec(&v).unwrap()),
        Err(Error::Format)
    ));
}
