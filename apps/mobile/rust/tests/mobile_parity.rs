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
#[path = "../src/flow.rs"]
mod flow;

fn fields(runtime: &mut IbexAppCarrier, log: &str, code: u8, n: i64) -> Vec<Value> {
    let args = Value::list(vec![
        Value::str(log),
        Value::from((code as char).to_string()),
        Value::Number(n as f64),
    ])
    .to_bytes();
    let reply = runtime.call_reply("desk", &args);
    let Reply::Called(Ok(bytes)) = reply else {
        panic!("invalid reply {reply:?} for {log}")
    };
    let Value::Record(fields) = Value::from_bytes(&bytes).unwrap() else {
        panic!("bad shape")
    };
    fields.to_vec()
}
#[test]
fn generated_global_receipts_and_previews_match_rust() {
    use youthfinlab_data::{desk, won};
    let mut app = carrier();
    for seed in 0..16 {
        let mut log = String::new();
        let mut game = desk::session();
        for step in 0..12 {
            for j in 0..6 {
                let code = b"abABxX"[(j + seed + step) % 6];
                let n = ((step + seed * 3 + j) % 9 + 1) as i64;
                let values = fields(&mut app, &log, code, n);
                let text = |i: usize| values[i].as_str().unwrap();
                let r = game.report();
                for (i, v) in [
                    (5, r.assets),
                    (6, r.assets - 100000),
                    (8, r.won),
                    (23, r.kr_stock),
                    (24, r.us_stock),
                    (25, r.fx_gain),
                    (26, r.dividends),
                    (27, -r.fees),
                    (28, -r.rounding_loss),
                ] {
                    assert_eq!(text(i), won(v), "field {i} {log}");
                }
                assert_eq!(text(9), format!("${:.2}", r.cents as f64 / 100.));
                let cmd = desk::instruction(&game, code, n).unwrap();
                let preview = game.preview(cmd);
                assert_eq!(
                    text(31).is_empty(),
                    preview.is_ok(),
                    "{} {log}",
                    code as char
                );
                if let Ok(next) = preview {
                    assert_eq!(
                        text(35),
                        format!("{}  ·  ${:.2}", won(next.won), next.cents as f64 / 100.)
                    );
                    assert_eq!(text(34), won(next.fees - r.fees));
                    if j % 2 == seed % 2 {
                        game.apply(cmd).unwrap();
                        log = format!("{log}{}{n}", code as char);
                        assert_eq!(text(36), log);
                    }
                }
            }
            if step < 11 {
                game.apply(youthfinlab_data::game::timeline::global::Order::Next)
                    .unwrap();
                log.push_str("n1");
            }
        }
        assert_eq!(desk::replay(&log).unwrap().report(), game.report());
    }
}
#[test]
fn mobile_tape_matches_all_pinned_dates() {
    use youthfinlab_data::desk;
    let Some(file) = std::env::var_os("YFL_FED") else {
        return;
    };
    let rates =
        youthfinlab_data::game::timeline::fx::Rates::federal_reserve(&std::fs::read(file).unwrap())
            .unwrap();
    for (date, rate) in desk::OBS {
        assert_eq!(
            rates
                .at(date, youthfinlab_data::game::timeline::Currency::USD)
                .unwrap()
                .rate,
            rate
        );
    }
}

fn native_view(path: Option<&std::path::Path>, log: &str, code: u8, n: i64) -> Vec<Value> {
    let args = Value::list(vec![
        Value::str(log),
        Value::from((code as char).to_string()),
        Value::Number(n as f64),
    ])
    .to_bytes();
    let result = youthfinlab_data::native::answer(path, &args).unwrap();
    let Value::Record(record) = Value::from_bytes(&result).unwrap() else {
        panic!("invalid view")
    };
    record.to_vec()
}
#[test]
fn native_cold_start_reset_and_corruption() {
    let dir = std::env::temp_dir().join(format!(
        "invest-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("game.save");
    let show = |log: &str| native_view(Some(&path), log, b'a', 1);
    assert_eq!(show("~")[37].as_str(), Some(""));
    assert!(!path.exists());
    let log = "a2n1a3n1n1";
    let open = show(log);
    assert_eq!(open[38].as_str(), Some("자동 저장"));
    let restored = show("~");
    assert_eq!(&open[1..], &restored[1..]);
    assert_eq!(restored[36].as_str(), Some("a2n1a3n1n1a1"));
    std::fs::write(&path, b"a3\ncorrupt").unwrap();
    assert_eq!(show("~")[38].as_str(), Some("복구 실패"));
    assert_eq!(std::fs::read(&path).unwrap(), b"a3\ncorrupt");
    show("");
    assert_eq!(show("~")[37].as_str(), Some(""));
    assert_eq!(
        native_view(Some(&path.join("bad")), "a1", b'a', 1)[38].as_str(),
        Some("저장 실패")
    );
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
#[test]
fn native_and_ibex_have_same_abi_for_both_markets() {
    let mut runtime = carrier();
    let mut log = String::new();
    for step in 0..12 {
        for code in *b"abABxX" {
            for n in [1, 3, 9] {
                let a = native_view(None, &log, code, n);
                let b = fields(&mut runtime, &log, code, n);
                assert_eq!(a, b, "step={step} code={code} n={n}");
            }
        }
        if step == 0 {
            log.push_str("a2b1x1")
        }
        if step == 1 {
            log.push_str("a3b1")
        }
        if step != 11 {
            log.push_str("n1")
        }
    }
}

#[test]
fn weekly_response_matches_native() {
    let mut app = carrier();
    for n in 0..4 {
        for choices in ["iiiiii", "mmmmmm", "cccccc", "icmmci", "mcimic"] {
            for len in 0..=6 {
                let key = format!("{n}{}", &choices[..len]);
                for key in [key, format!("@{n}{choices}{len}"), format!("~{n}")] {
                    let args = Value::list(vec![Value::str(&key)]).to_bytes();
                    let Reply::Called(Ok(b)) = app.call_reply("scenario", &args) else {
                        panic!("{key}")
                    };
                    let a = youthfinlab_data::native::scenario_answer(&args).unwrap();
                    assert_eq!(
                        Value::from_bytes(&a).unwrap(),
                        Value::from_bytes(&b).unwrap(),
                        "{key}"
                    );
                }
            }
        }
    }
    for s in ["~5", "~0i", "@0imcccc7", "@0imxccc1", "4", "0x", "1ccccccc"] {
        assert!(
            youthfinlab_data::native::scenario_answer(&Value::list(vec![Value::str(s)]).to_bytes())
                .is_none()
        );
    }
}

#[test]
fn weekly_cold_start_isolated_corruption_and_read_only_movie() {
    use youthfinlab_data::native::weekly;
    let dir = std::env::temp_dir().join(format!("invest-weekly-test-{}", std::process::id()));
    let path = dir.join("practice.save");
    let show = |s: &str| {
        let b = weekly(Some(&path), &Value::list(vec![Value::str(s)]).to_bytes()).unwrap();
        let Value::Record(fields) = Value::from_bytes(&b).unwrap() else {
            panic!()
        };
        fields
    };
    assert_eq!(show("~0")[14].as_str(), Some("0"));
    let before = show("0im");
    assert_eq!(&show("~0")[1..], &before[1..]);
    show("1mm");
    let end = show("0imcccc");
    for i in 0..=6 {
        let r = show(&format!("@0imcccc{i}"));
        assert_eq!(r[14].as_str(), Some(&"0imcccc"[..i + 1]));
        assert_eq!(&show("~0")[1..], &end[1..]);
    }
    show("0");
    assert_eq!(show("~0")[14].as_str(), Some("0"));
    assert_eq!(show("~1")[14].as_str(), Some("1mm"));
    let save = dir.join("invest-weekly-v1-1.save");
    std::fs::write(&save, b"bad").unwrap();
    assert_eq!(show("~1")[15].as_str(), Some("복구 실패"));
    assert_eq!(std::fs::read(&save).unwrap(), b"bad");
    assert!(!path.exists());
    std::fs::remove_file(save).unwrap();
    std::fs::remove_file(dir.join("invest-weekly-v1-0.save")).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn story_packet_is_once_per_commit_and_respects_switches() {
    use youthfinlab_data::native::weekly;
    let dir = std::env::temp_dir().join(format!("story-{}", std::process::id()));
    let path = dir.join("practice.save");
    let packet = dir.join("story-fx/impact.bin");
    let show = |s: &str| weekly(Some(&path), &Value::list(vec![Value::str(s)]).to_bytes());
    for invalid in ["+11", "+110", "+230i", "+00~0", "+11@0imcccc3"] {
        assert!(show(invalid).is_none());
    }
    show("+002c").unwrap();
    assert!(!packet.exists());
    show("+012cc").unwrap();
    assert_eq!(std::fs::read(&packet).unwrap(), [1, 1]);
    std::fs::remove_file(&packet).unwrap();
    show("+112cci").unwrap();
    let buf = std::fs::read(&packet).unwrap();
    assert_eq!(&buf[..6], b"\x04\x01RIFF");
    std::fs::remove_file(&packet).unwrap();
    for s in ["+112cci", "~2", "@2cciccc3", "2"] {
        show(s).unwrap();
        assert!(!packet.exists());
    }
    show("+103ccm").unwrap();
    assert_eq!(&std::fs::read(&packet).unwrap()[..6], b"\x05\x00RIFF");
    std::fs::remove_file(packet).unwrap();
    for n in [2, 3] {
        std::fs::remove_file(dir.join(format!("invest-weekly-v1-{n}.save"))).unwrap();
    }
    std::fs::remove_dir(dir.join("story-fx")).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
