#[path = "../src/mobile.rs"]
mod mobile;
use exact_data_seam::Value;
use exact_engine_api::Reply;
use exact_js_ibex::IbexAppCarrier;
use youthfinlab_data::{game::Game, portfolio};

// Set YFL_IBC to check the bytecode extracted from an actual build.
fn carrier() -> IbexAppCarrier {
    let contract = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../app.contract");
    let plan = contract::compile_path(&contract).unwrap();
    let bytes = match std::env::var_os("YFL_IBC") {
        Some(path) => std::fs::read(path).expect("read packaged bytecode"),
        None => {
            exact_js_ibex_compile::compile_module("app.ts", &mobile::source())
                .unwrap()
                .bytes
        }
    };
    IbexAppCarrier::from_plan(plan, bytes, Default::default()).unwrap()
}
fn compare(runtime: &mut IbexAppCarrier, log: &str) {
    let args = Value::list(vec![Value::str(log)]).to_bytes();
    let Reply::Called(Ok(reply)) = runtime.call_reply("portfolio", &args) else {
        panic!("failed call: {log}")
    };
    assert_eq!(
        Value::from_bytes(&reply).unwrap(),
        portfolio(&Game::replay(log)),
        "history: {log}"
    );
}
#[test]
fn all_opening_allocations_match_mobile() {
    let mut runtime = carrier();
    for a in 0..=10 {
        for b in 0..=10 - a {
            for c in 0..=10 - a - b {
                let log = format!("{}{}{}102", "a".repeat(a), "b".repeat(b), "c".repeat(c));
                compare(&mut runtime, &log);
            }
        }
    }
}
#[test]
fn every_step_matches_including_rejections_and_restarts() {
    let mut runtime = carrier();
    for log in [
        "abc1Ab2Bc4",
        "333",
        "aaaaaaaaaab0AAAAAAAAAAA1c2a",
        "ABC?5c0Cc1bB3",
        "bbbbbbbbbb2B4ac0",
    ] {
        for end in 0..=log.len() {
            compare(&mut runtime, &log[..end]);
        }
    }
}

#[test]
fn order_and_chart_match_for_every_stock_day_and_side() {
    let mut runtime = carrier();
    for log in ["", "abc1", "abc1abc2", "abc123", "aaaaaaaaaa"] {
        for code in ["a", "b", "c", "A", "B", "C"] {
            for lots in 0..=14 {
                for point in 0..8 {
                    let args = Value::list(vec![
                        Value::str(log),
                        Value::str(code),
                        Value::Number(lots as f64),
                        Value::Number(point as f64),
                    ])
                    .to_bytes();
                    let Reply::Called(Ok(reply)) = runtime.call_reply("ticket", &args) else {
                        panic!("ticket failed {log} {code}")
                    };
                    let expected = Value::record(
                        youthfinlab_data::order::fields(log, code, lots, point)
                            .into_iter()
                            .map(|(_, v)| v)
                            .collect(),
                    );
                    assert_eq!(
                        Value::from_bytes(&reply).unwrap(),
                        expected,
                        "{log} {code} {lots} {point}"
                    );
                }
            }
        }
    }
}
