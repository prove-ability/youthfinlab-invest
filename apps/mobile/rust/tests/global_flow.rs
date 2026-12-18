use game_engine::timeline::{Currency::*, fx::Rates, global::Order::*, *};
use invest_server::settle_global;
use youthfinlab_data::open_global;

#[test]
fn corrupted_rates_fail_before_trading() {
    let kr = practice(KRW);
    let us = practice(USD);
    let k = serde_json::to_vec(&kr).unwrap();
    let u = serde_json::to_vec(&us).unwrap();
    assert!(matches!(
        open_global(&k, &u, &[0; 32], 10, None),
        Err(Error::Corrupt)
    ));
    assert_eq!(settle_global(kr, us, &[], 10, &[]), Err(Error::Corrupt));
}

#[test]
#[ignore = "requires verified Fed archive, run tools/fetch_fed.py first"]
fn fed_archive_end_to_end() {
    let path = std::env::var_os("YFL_FED")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/fed.bin")
        });
    let data = std::fs::read(path).unwrap();
    let table = Rates::federal_reserve(&data).unwrap();
    assert_eq!(table.at(19810413, USD).unwrap().rate, 6754000);
    assert_eq!(table.at(20080915, USD).unwrap().rate, 11178500);
    assert_eq!(table.at(20080916, KRW).unwrap().date, 20080915);
    assert_eq!(table.at(20240101, USD).unwrap().date, 20231229);
    assert_eq!(table.at(20261211, USD).unwrap().rate, 13252800);
    assert_eq!(table.history(20261211, USD).unwrap().len(), 11412);
    let kr = practice(KRW);
    let us = practice(USD);
    let k = serde_json::to_vec(&kr).unwrap();
    let u = serde_json::to_vec(&us).unwrap();
    let mut g = open_global(&k, &u, &data, 10, None).unwrap();
    assert_eq!(g.current().fix.rate, 13339900);
    g.apply(Buy {
        market: KRW,
        symbol: 0,
        qty: 2,
        auto_fx: false,
    })
    .unwrap();
    g.apply(Next).unwrap();
    assert_eq!(g.current().fix.rate, 13243000);
    g.apply(Buy {
        market: USD,
        symbol: 0,
        qty: 3,
        auto_fx: true,
    })
    .unwrap();
    let save = g.save().unwrap();
    assert_eq!(
        settle_global(kr.clone(), us.clone(), &data, 10, &save),
        Err(Error::Incomplete)
    );
    drop(g);
    let mut g = open_global(&k, &u, &data, 10, Some(&save)).unwrap();
    while !g.finished() {
        let s = g.current();
        if s.date == 20240312 && s.market == USD {
            g.apply(Sell {
                market: USD,
                symbol: 0,
                qty: 2,
            })
            .unwrap();
            g.apply(SellUsd(1000)).unwrap();
        }
        g.apply(Next).unwrap();
    }
    let r = g.report();
    assert_eq!(
        (r.assets, r.kr_stock, r.us_stock, r.dividends),
        (117425, 6000, 10541, 1191)
    );
    assert_eq!(
        (r.fx_gain, r.fees, r.rounding_loss, r.drawdown_bps),
        (-252, 54, 1, 814)
    );
    assert_eq!(settle_global(kr, us, &data, 10, &g.save().unwrap()), Ok(r));
}
