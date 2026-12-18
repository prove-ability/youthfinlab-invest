#[path = "../src/mobile.rs"]
mod mobile;
use exact_data_seam::Value;
use exact_engine_api::Reply;
use exact_js_ibex::IbexAppCarrier;
use youthfinlab_data::game::Game;

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap();
    let plan = contract::compile_path(&root.join("app.contract")).unwrap();
    let source = mobile::source();
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    let (artifact, output) = if first.as_deref() == Some(std::ffi::OsStr::new("--emit-ibc")) {
        (None, Some(args.next().expect("destination for --emit-ibc")))
    } else {
        (first, None)
    };
    assert!(args.next().is_none(), "unexpected package argument");
    let bytes = match &artifact {
        Some(path) => std::fs::read(path).expect("read packaged app.ibc"),
        None => {
            exact_js_ibex_compile::compile_module("app.ts", &source)
                .unwrap()
                .bytes
        }
    };
    let mut carrier = IbexAppCarrier::from_plan(plan, bytes.clone(), Default::default()).unwrap();
    for log in [
        "",
        "a",
        "Ab",
        "aaaaaaaaaab",
        "a2A03",
        "aaaabc012",
        "333",
        "abc1A2c4",
        "bbbbb0cc1a2",
        "abc012aaa",
    ] {
        let args = Value::list(vec![Value::str(log)]).to_bytes();
        let Reply::Called(Ok(result)) = carrier.call_reply("portfolio", &args) else {
            panic!("invalid mobile reply for {log}")
        };
        assert_eq!(
            Value::from_bytes(&result).unwrap(),
            youthfinlab_data::portfolio(&Game::replay(log)),
            "{log}"
        );
    }
    if let Some(destination) = output {
        std::fs::write(destination, bytes).expect("write verified Ibex module");
    } else if artifact.is_none() {
        std::fs::write(root.join("app.ts"), source).unwrap();
    }
    println!("Verified 10 mobile portfolios against Rust");
}
