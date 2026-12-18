use super::*;
use exact_core_engine::CoreEngine;
use exact_core_plan::StyleColumn;
use exact_engine_api::{Answered, Calls, Engine, Event, Question, Verdict};
use youthfinlab_data::{
    contributions,
    game::{self, CAPITAL},
    order, won,
};

thread_local! {
    static STORE:std::cell::RefCell<Option<std::path::PathBuf>>=const{std::cell::RefCell::new(None)};
    static NATIVE:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
    static APP:std::cell::RefCell<IbexAppCarrier>=std::cell::RefCell::new(carrier());
}
fn drain(engine: &mut CoreEngine) {
    for _ in 0..32 {
        let calls = engine.take_calls();
        if calls.is_empty() {
            return;
        }
        for call in calls {
            let reply = if NATIVE.get() && call.source.as_str() == "scenario" {
                Reply::Called(Ok(STORE.with(|path| {
                    youthfinlab_data::native::weekly(path.borrow().as_deref(), &call.args).unwrap()
                })))
            } else if NATIVE.get() && call.source.as_str() == "desk" {
                Reply::Called(Ok(
                    youthfinlab_data::native::answer(None, &call.args).unwrap()
                ))
            } else {
                APP.with(|app| app.borrow_mut().call_reply(&call.source, &call.args))
            };
            assert!(
                matches!(&reply, Reply::Called(Ok(_))),
                "{}: {reply:?}",
                call.source
            );
            assert!(matches!(
                engine.deliver(&call.capability, reply),
                Verdict::Accepted | Verdict::Cancelled
            ));
        }
        engine.run();
    }
    panic!("unsettled calls");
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
    drain(engine);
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
    drain(&mut engine);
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
    drain(engine);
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
        drain(&mut e);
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

fn desktop(width: f64) -> CoreEngine {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../app.contract");
    let plan = contract::compile_path(&path).unwrap();
    let mut host = caltrain::host_inputs();
    host.viewport.width = width as _;
    let mut e = CoreEngine::new(plan, 1, host).unwrap();
    e.open("/").unwrap();
    drain(&mut e);
    caltrain::present(&mut e);
    e
}
fn clicks(e: &mut CoreEngine, ids: &[&str]) {
    for id in ids {
        press(e, id);
    }
}
#[test]
fn native_global_episode() {
    NATIVE.set(true);
    global_complete_episode_and_restart();
    NATIVE.set(false);
}
#[test]
fn global_complete_episode_and_restart() {
    for width in [320., 390., 430.] {
        let mut e = desktop(width);
        assert_eq!(text(&mut e, "global-total"), "100,000원");
        assert!(visible(&mut e, "fx-chart-0"));
        clicks(&mut e, &["open-a", "desk-plus"]);
        assert_eq!(text(&mut e, "desk-amount"), "20,000원");
        clicks(&mut e, &["submit-desk", "next-close", "close-bulletin"]);
        assert!(visible(&mut e, "fx-chart-1"));
        clicks(&mut e, &["open-a", "desk-plus", "desk-plus", "submit-desk"]);
        for (i, title) in [
            "현금 배당",
            "현금 배당",
            "주식 분할",
            "주식 분할",
            "영업 중단",
            "영업 중단",
            "상장폐지",
            "상장폐지",
            "한국장 마감",
            "투자 종료",
        ]
        .iter()
        .enumerate()
        {
            press(&mut e, "next-close");
            assert_eq!(text(&mut e, "cue-title"), *title);
            press(&mut e, "close-bulletin");
            if i == 5 {
                clicks(
                    &mut e,
                    &[
                        "open-a",
                        "side-sell",
                        "desk-plus",
                        "submit-desk",
                        "open-x",
                        "side-sell",
                    ],
                );
                for _ in 0..4 {
                    press(&mut e, "desk-plus");
                }
                press(&mut e, "submit-desk");
            }
        }
        let game = youthfinlab_data::desk::replay("a2n1a3n1n1n1n1n1n1A2X5n1n1n1n1").unwrap();
        let r = game.report();
        assert_eq!(text(&mut e, "global-total"), won(r.assets));
        assert_eq!(text(&mut e, "report-fx"), won(r.fx_gain));
        assert_eq!(text(&mut e, "report-fees"), won(-r.fees));
        assert_eq!(text(&mut e, "report-income"), won(r.dividends));
        assert!(!visible(&mut e, "next-close"));
        clicks(&mut e, &["again", "erase-no"]);
        assert!(visible(&mut e, "final-report"));
        clicks(&mut e, &["again", "erase-yes"]);
        assert_eq!(text(&mut e, "global-total"), "100,000원");
    }
}
#[test]
fn global_cancel_short_sell_and_fx() {
    let mut e = desktop(375.);
    clicks(&mut e, &["open-a", "side-sell"]);
    assert!(visible(&mut e, "desk-block"));
    assert!(!visible(&mut e, "submit-desk"));
    clicks(&mut e, &["desk-back", "open-x", "desk-plus", "desk-back"]);
    assert_eq!(text(&mut e, "desk-usd"), "$0.00");
    clicks(&mut e, &["open-x", "desk-plus", "submit-desk"]);
    assert_eq!(text(&mut e, "desk-usd"), "$2.00");
    assert_eq!(text(&mut e, "desk-won"), "97,329원");
    clicks(&mut e, &["open-x", "side-sell", "submit-desk"]);
    assert_eq!(text(&mut e, "desk-usd"), "$1.00");
    clicks(&mut e, &["start", "exit-practice"]);
    assert_eq!(text(&mut e, "desk-usd"), "$1.00");
}
#[test]
fn global_never_repeats_an_order_on_rapid_press() {
    let mut e = desktop(390.);
    press(&mut e, "open-a");
    tap(&mut e, "submit-desk");
    tap(&mut e, "next-close");
    elapse(&mut e, 400.);
    assert_eq!(text(&mut e, "desk-won"), "90,000원");
    assert_eq!(text(&mut e, "step"), "1 / 12");
}

#[test]
fn historical_weeks_end_to_end() {
    for native in [false, true] {
        NATIVE.set(native);
        for width in [320., 390., 430.] {
            let mut e = desktop(width);
            clicks(
                &mut e,
                &["open-a", "submit-desk", "scenarios", "motion", "chapter-0"],
            );
            assert_eq!(text(&mut e, "week-date"), "2011.1.7");
            assert_eq!(text(&mut e, "week-intel"), "$20.66");
            tap(&mut e, "pick-i");
            tap(&mut e, "pick-m");
            elapse(&mut e, 360.);
            assert_eq!(text(&mut e, "week-total"), "$100.37");
            assert_eq!(text(&mut e, "week-fill"), "INTC  $20.71 → $21.08");
            clicks(&mut e, &["pick-m", "pick-c", "pick-c", "pick-c", "pick-c"]);
            assert_eq!(text(&mut e, "week-heading"), "투자 리포트");
            assert_eq!(text(&mut e, "week-total"), "$100.23");
            assert!(!visible(&mut e, "pick-i"));
            clicks(&mut e, &["chapter-list", "chapter-3"]);
            assert_eq!(text(&mut e, "week-date"), "2011.5.13");
            assert_eq!(text(&mut e, "week-total"), "$100.00");
            press(&mut e, "scenario-exit");
            assert_eq!(text(&mut e, "desk-won"), "90,000원");
        }
    }
    NATIVE.set(false);
}

fn settle_week(e: &mut CoreEngine) {
    for _ in 0..19 {
        elapse(e, 52.);
    }
}
#[test]
fn weekly_reveal_and_reel() {
    for native in [false, true] {
        NATIVE.set(native);
        let mut e = desktop(390.);
        clicks(&mut e, &["scenarios", "chapter-0"]);
        tap(&mut e, "pick-i");
        assert!(visible(&mut e, "skip-week"));
        assert!(!visible(&mut e, "pick-m"));
        assert_eq!(text(&mut e, "week-total"), "•••");
        elapse(&mut e, 155.);
        assert_eq!(text(&mut e, "week-total"), "•••");
        settle_week(&mut e);
        assert_eq!(text(&mut e, "week-total"), "$100.37");
        assert_eq!(text(&mut e, "week-cue"), "▲ 수익");
        clicks(&mut e, &["pick-m", "skip-week"]);
        assert_eq!(text(&mut e, "week-cue"), "▼ 손실");
        for _ in 0..4 {
            press(&mut e, "pick-c");
            settle_week(&mut e);
        }
        assert_eq!(text(&mut e, "week-cue"), "◆ 현금");
        assert_eq!(text(&mut e, "medal"), "★ ★ ☆   수익 달성");
        press(&mut e, "replay");
        settle_week(&mut e);
        assert_eq!(text(&mut e, "week-total"), "$100.37");
        assert!(!visible(&mut e, "pick-i"));
        for _ in 0..6 {
            elapse(&mut e, 1400.);
            settle_week(&mut e);
        }
        assert_eq!(text(&mut e, "week-total"), "$100.23");
        assert!(visible(&mut e, "replay"));
        clicks(
            &mut e,
            &["replay", "stop-reel", "reset-week", "cancel-week"],
        );
        assert_eq!(text(&mut e, "week-total"), "$100.23");
        clicks(&mut e, &["reset-week", "confirm-week"]);
        assert_eq!(text(&mut e, "week-total"), "$100.00");
    }
    NATIVE.set(false);
}

#[test]
fn weekly_restart_during_reveal_does_not_double_trade() {
    let dir = std::env::temp_dir().join(format!("weekly-ui-test-{}", std::process::id()));
    NATIVE.set(true);
    STORE.with(|path| path.replace(Some(dir.join("practice.save"))));
    {
        let mut first = desktop(320.);
        clicks(&mut first, &["scenarios", "chapter-0"]);
        tap(&mut first, "pick-i");
        assert!(visible(&mut first, "skip-week"));
        assert_eq!(text(&mut first, "week-total"), "•••");
    }
    let mut next = desktop(430.);
    clicks(&mut next, &["scenarios", "chapter-0"]);
    assert_eq!(text(&mut next, "week-save"), "자동 저장");
    assert_eq!(text(&mut next, "week-total"), "$100.37");
    assert!(!visible(&mut next, "skip-week"));
    clicks(
        &mut next,
        &["pick-m", "skip-week", "chapter-list", "chapter-3"],
    );
    assert_eq!(text(&mut next, "week-total"), "$100.00");
    clicks(&mut next, &["chapter-list", "chapter-0"]);
    assert_eq!(text(&mut next, "week-total"), "$100.23");
    clicks(
        &mut next,
        &["reset-week", "confirm-week", "chapter-list", "chapter-0"],
    );
    assert_eq!(text(&mut next, "week-total"), "$100.00");
    STORE.with(|path| path.replace(None));
    NATIVE.set(false);
    let saved = dir.join("invest-weekly-v1-0.save");
    std::fs::write(&saved, b"truncated").unwrap();
    STORE.with(|path| path.replace(Some(dir.join("practice.save"))));
    NATIVE.set(true);
    let mut corrupted = desktop(390.);
    clicks(&mut corrupted, &["scenarios", "chapter-0"]);
    assert!(visible(&mut corrupted, "damaged"));
    assert!(!visible(&mut corrupted, "pick-i"));
    assert_eq!(std::fs::read(&saved).unwrap(), b"truncated");
    clicks(&mut corrupted, &["reset-week", "confirm-week"]);
    assert!(visible(&mut corrupted, "pick-i"));
    STORE.with(|path| path.replace(None));
    NATIVE.set(false);
    std::fs::remove_file(dir.join("story-fx/impact.bin")).unwrap();
    std::fs::remove_dir(dir.join("story-fx")).unwrap();
    std::fs::remove_file(saved).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn story_shocks_toggle_and_replay() {
    for native in [false, true] {
        NATIVE.set(native);
        for (chapter, headline) in [
            ("chapter-2", "INTC 급등  +9.88%"),
            ("chapter-3", "MSFT 폭락  -4.24%"),
        ] {
            let mut e = desktop(390.);
            clicks(&mut e, &["scenarios", "sound-toggle", "touch-toggle"]);
            assert_eq!(text(&mut e, "sound-state"), "효과음 꺼짐");
            assert_eq!(text(&mut e, "touch-state"), "햅틱 꺼짐");
            press(&mut e, chapter);
            for _ in 0..2 {
                clicks(&mut e, &["pick-c", "skip-week"]);
            }
            assert!(!visible(&mut e, "breaking"));
            tap(&mut e, "pick-c");
            assert!(!visible(&mut e, "breaking"));
            for _ in 0..6 {
                elapse(&mut e, 52.);
            }
            assert_eq!(text(&mut e, "headline"), headline);
            settle_week(&mut e);
            assert_eq!(text(&mut e, "week-total"), "$100.00");
            press(&mut e, "toggle-chart");
            assert!(visible(&mut e, "profit-chart"));
            press(&mut e, "toggle-chart");
            for _ in 0..3 {
                clicks(&mut e, &["pick-i", "skip-week"]);
            }
            assert!(text(&mut e, "profile").contains("관망"));
            assert!(visible(&mut e, "goal"));
            press(&mut e, "replay");
            settle_week(&mut e);
            assert!(!visible(&mut e, "breaking"));
            assert!(!visible(&mut e, "profile"));
        }
    }
    NATIVE.set(false);
}
