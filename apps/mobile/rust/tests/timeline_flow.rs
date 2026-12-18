use invest_server::settle_timeline;
use youthfinlab_data::{
    game::timeline::{Command::*, *},
    open_timeline,
};

#[test]
fn play_save_resume_and_settle_both_markets() {
    for (currency, scale) in [(Currency::KRW, 100), (Currency::USD, 10)] {
        let episode = practice(currency);
        let data = serde_json::to_vec(&episode).unwrap();
        let mut game = open_timeline(&data, None).unwrap();
        assert_eq!(game.currency(), currency);
        assert_eq!(game.visible().len(), 1);
        assert_eq!(game.symbols(), ["LAB-A", "LAB-B"]);
        assert!(game.attribution().contains("가상"));
        game.apply(Buy { symbol: 0, qty: 4 }).unwrap();
        game.apply(Buy { symbol: 1, qty: 3 }).unwrap();
        game.apply(Next).unwrap();
        assert_eq!(game.report().dividends, 8 * scale);
        let checkpoint = game.save().unwrap();
        assert_eq!(
            settle_timeline(episode.clone(), &checkpoint),
            Err(Error::Incomplete)
        );
        drop(game);
        let mut game = open_timeline(&data, Some(&checkpoint)).unwrap();
        assert_eq!(game.visible().len(), 2);
        game.apply(Next).unwrap();
        assert_eq!(game.visible().last().unwrap().date, 20240311);
        assert_eq!(game.positions()[0].qty, 8);
        game.apply(Next).unwrap();
        game.apply(Sell { symbol: 0, qty: 2 }).unwrap();
        game.apply(Next).unwrap();
        assert_eq!(game.positions()[1].qty, 0);
        game.apply(Next).unwrap();
        let expected = Report {
            cash: 488 * scale,
            assets: 878 * scale,
            realized: -220 * scale,
            unrealized: 90 * scale,
            dividends: 8 * scale,
            return_bps: -1220,
            max_drawdown_bps: (1018 - 788) * 10_000 / 1018,
            trades: 3,
        };
        assert_eq!(game.report(), &expected);
        assert_eq!(
            settle_timeline(episode, &game.save().unwrap()),
            Ok(expected)
        );
    }
}

#[test]
fn future_changes_are_invisible_before_event() {
    let e = practice(Currency::USD);
    let mut changed = e.clone();
    changed.days[5].news = vec!["secret".into()];
    changed.days[5].quotes[0].bar.as_mut().unwrap().low = 1;
    let mut a = Session::start(e).unwrap();
    let mut b = Session::start(changed).unwrap();
    for cmd in [Buy { symbol: 0, qty: 3 }, Next, Next, Next, Next] {
        a.apply(cmd).unwrap();
        b.apply(cmd).unwrap();
        assert_eq!(a.visible(), b.visible());
        assert_eq!(a.report(), b.report());
    }
    a.apply(Next).unwrap();
    b.apply(Next).unwrap();
    assert_ne!(a.visible(), b.visible());
}
