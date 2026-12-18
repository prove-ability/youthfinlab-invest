use super::*;
use exact_core_engine::CoreEngine;
use exact_core_plan::StyleColumn;
use exact_engine_api::{Answered, Engine, Event, Question, Verdict};

// CoreEngine consumes positional records after the module loader checks the field order.
#[derive(Clone, Copy)]
struct LoadedMarket;
impl DataSource for LoadedMarket {
    fn query(&mut self, source: &str, args: &[Value]) -> Result<Value, DataError> {
        let Value::Record(response) = Market.query(source, args)? else {
            panic!("missing record envelope")
        };
        Ok(response[1].clone())
    }
}
fn node(engine: &mut CoreEngine, id: &str) -> u32 {
    match engine.sync(Question::Find { test_id: id.into() }) {
        Ok(Answered::Node(Some(n))) => n,
        other => panic!("{id}: {other:?}"),
    }
}
fn tap(engine: &mut CoreEngine, id: &str) {
    let node = node(engine, id);
    assert_eq!(engine.post(Event::Press { node }), Verdict::Queued);
    assert_eq!(engine.run(), Verdict::Accepted);
    caltrain::drain_calls(engine, &mut LoadedMarket);
    caltrain::present(engine);
}
fn assets(engine: &mut CoreEngine) -> String {
    let node = node(engine, "assets");
    let Ok(Answered::Texts(mut texts)) = engine.sync(Question::Text { node }) else {
        panic!("assets missing")
    };
    texts.pop().unwrap()
}

fn open_game() -> CoreEngine {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../app.contract");
    let plan = contract::compile_path(&path).unwrap();
    let mut engine = CoreEngine::new(plan, 1, caltrain::host_inputs()).unwrap();
    engine.open("/").unwrap();
    caltrain::drain_calls(&mut engine, &mut LoadedMarket);
    caltrain::present(&mut engine);
    tap(&mut engine, "start");
    elapse(&mut engine, 350.0);
    engine
}

fn elapse(engine: &mut CoreEngine, ms: f64) {
    assert_eq!(
        engine.post(Event::Clock { by_ms: Some(ms) }),
        Verdict::Queued
    );
    assert_eq!(engine.run(), Verdict::Accepted);
    caltrain::drain_calls(engine, &mut LoadedMarket);
    caltrain::present(engine);
}

fn press(engine: &mut CoreEngine, id: &str) {
    tap(engine, id);
    elapse(engine, 350.0);
}
fn text(engine: &mut CoreEngine, id: &str) -> String {
    let node = node(engine, id);
    let Ok(Answered::Texts(mut lines)) = engine.sync(Question::Text { node }) else {
        panic!("{id}")
    };
    lines.pop().unwrap()
}
#[test]
fn chart_and_cancel_do_not_place_an_order() {
    let mut e = open_game();
    press(&mut e, "stock-0");
    assert_eq!(text(&mut e, "price"), "10,000원");
    press(&mut e, "point-0");
    assert_eq!(text(&mut e, "selected"), "8,200원");
    press(&mut e, "plus");
    assert_eq!(text(&mut e, "quantity"), "200주");
    assert_eq!(text(&mut e, "amount"), "2,000,000원");
    assert_eq!(text(&mut e, "after"), "8,000,000원");
    press(&mut e, "back");
    press(&mut e, "stock-1");
    assert_eq!(text(&mut e, "owned"), "보유 0주");
    assert_eq!(text(&mut e, "after"), "9,000,000원");
    assert_eq!(text(&mut e, "selected"), "10,000원");
    press(&mut e, "sell");
    assert_eq!(text(&mut e, "blocked"), "매도할 주식이 없어요");
}
#[test]
fn max_purchase_and_partial_sale() {
    let mut e = open_game();
    for id in ["stock-2", "max", "plus"] {
        press(&mut e, id);
    }
    assert_eq!(text(&mut e, "quantity"), "1000주");
    assert_eq!(text(&mut e, "after"), "0원");
    press(&mut e, "confirm");
    assert_eq!(text(&mut e, "receipt"), "온기생활  1000주 매수 완료");
    press(&mut e, "stock-2");
    assert_eq!(text(&mut e, "blocked"), "매수할 현금이 부족해요");
    press(&mut e, "sell");
    press(&mut e, "minus");
    assert_eq!(text(&mut e, "quantity"), "100주");
    press(&mut e, "plus");
    press(&mut e, "confirm");
    assert_eq!(text(&mut e, "cash"), "현금  2,000,000원");
    press(&mut e, "stock-2");
    assert_eq!(text(&mut e, "owned"), "보유 800주");
}
#[test]
fn rapid_taps_do_not_confirm_or_skip_a_screen() {
    let mut e = open_game();
    tap(&mut e, "stock-0");
    tap(&mut e, "confirm");
    elapse(&mut e, 350.0);
    assert_eq!(text(&mut e, "owned"), "보유 0주");
    tap(&mut e, "confirm");
    tap(&mut e, "stock-0");
    elapse(&mut e, 350.0);
    assert_eq!(text(&mut e, "cash"), "현금  9,000,000원");
    tap(&mut e, "choose");
    tap(&mut e, "reason-0");
    elapse(&mut e, 350.0);
    tap(&mut e, "reason-1");
    elapse(&mut e, 130.0);
    tap(&mut e, "stock-1");
    elapse(&mut e, 350.0);
    assert_eq!(assets(&mut e), "10,090,000원");
}
#[test]
fn play_and_reset() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../app.contract");
    let plan = contract::compile_path(&path).unwrap();
    for (column, width) in [(StyleColumn::Ios, 390.0), (StyleColumn::Web, 320.0)] {
        let mut host = caltrain::host_inputs();
        host.column = column;
        host.viewport.width = width;
        let mut e = CoreEngine::new(plan.clone(), 1, host).unwrap();
        e.open("/").unwrap();
        caltrain::drain_calls(&mut e, &mut LoadedMarket);
        caltrain::present(&mut e);
        for id in [
            "start", "stock-0", "plus", "confirm", "choose", "reason-2", "stock-0",
        ] {
            press(&mut e, id);
        }
        assert_eq!(text(&mut e, "price"), "10,900원");
        press(&mut e, "point-6");
        assert_eq!(text(&mut e, "selected"), "10,000원");
        for id in [
            "sell", "max", "confirm", "choose", "back", "choose", "reason-0", "choose", "reason-3",
        ] {
            press(&mut e, id);
        }
        assert_eq!(assets(&mut e), "10,180,000원");
        assert_eq!(text(&mut e, "gain-0"), "180,000원");
        assert_eq!(text(&mut e, "equity"), "0원");
        press(&mut e, "restart");
        press(&mut e, "start");
        assert_eq!(assets(&mut e), "10,000,000원");
    }
}
fn visible(e: &mut CoreEngine, id: &str) -> bool {
    matches!(
        e.sync(Question::Find { test_id: id.into() }),
        Ok(Answered::Node(Some(_)))
    )
}
#[test]
fn receipt_animates_once_then_clears_on_navigation() {
    let mut e = open_game();
    press(&mut e, "stock-0");
    tap(&mut e, "confirm");
    assert!(visible(&mut e, "receipt"));
    assert!(!visible(&mut e, "check"));
    elapse(&mut e, 100.);
    assert!(visible(&mut e, "check"));
    elapse(&mut e, 250.);
    assert!(visible(&mut e, "check"));
    press(&mut e, "stock-0");
    assert!(!visible(&mut e, "receipt"));
    press(&mut e, "sell");
    tap(&mut e, "confirm");
    assert_eq!(text(&mut e, "receipt"), "새싹테크  100주 매도 완료");
    assert!(!visible(&mut e, "check"));
    elapse(&mut e, 100.);
    assert!(visible(&mut e, "check"));
    assert_eq!(text(&mut e, "cash"), "현금  10,000,000원");
}
#[test]
fn each_chart_matches_all_selectable_prices_without_affecting_execution() {
    let mut e = open_game();
    for day in 0..3 {
        for stock in 0..3 {
            press(&mut e, &format!("stock-{stock}"));
            assert!(visible(&mut e, &format!("chart-{day}-{stock}")));
            for (i, p) in order::window(day, stock).into_iter().enumerate() {
                press(&mut e, &format!("point-{i}"));
                assert_eq!(text(&mut e, "selected"), won(p));
                assert_eq!(
                    text(&mut e, "amount"),
                    won(game::PRICES[day][stock] * game::LOT)
                );
            }
            press(&mut e, "back");
        }
        press(&mut e, "choose");
        press(&mut e, "reason-3");
    }
    for i in 0..3 {
        assert_eq!(text(&mut e, &format!("gain-{i}")), "0원");
    }
}
#[test]
fn gains_reconcile_for_every_three_day_mix() {
    for a in ["", "abc", "aaa", "cccccccccc", "abbbc"] {
        for b in ["", "A", "abc", "ABCa", "bcb"] {
            for c in ["", "ABC", "aaaa", "cc", "ABab"] {
                let g = Game::replay(&format!("{a}0{b}1{c}2"));
                assert_eq!(contributions(&g).iter().sum::<i64>(), g.assets() - CAPITAL);
            }
        }
    }
    assert_eq!(
        contributions(&Game::replay("abc0A1B2")),
        [90000, -110000, 30000]
    );
}
