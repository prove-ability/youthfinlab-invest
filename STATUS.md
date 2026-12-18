# Phase 1
- P1-engine → crates/game-engine and apps/server. Acceptance requires replay parity, invalid input coverage and wasm32 compilation. Local Rust suite passed 28 tests, including engine and server. wasm32 library built.
- P1-mobile → P1-engine + apps/mobile. Preserve com.youthfinlab.mobile. Local iOS tooling passed 22 unit tests. See Android evidence below and [macOS run](https://github.com/prove-ability/youthfinlab-invest/actions/runs/50278766622) for native verification.
- P1-CI → P1-mobile + tools/check.py. Use read-only Actions on standard runners. Initial [Linux checks](https://github.com/prove-ability/youthfinlab-invest/actions/runs/50278766617) passed. Local repository and APK validation suites passed 5 + 3 tests. Direct initial import, no PR. Self-review only.
- Android build.producer-unavailable (2) and cli.unexpected-argument (1) resolved by rebuilding the source CLI at its SDK path. Local ARM64 app-drop SHA256 7c01da2df6358579ec7a960858e718ee95f667aa82f1c3c2572b08786c551744 passed signature, application ID and three extracted-bytecode parity tests. No attached device or KVM access. No Play upload.
- P2 depends on P1. No real price data until commercial and offline distribution rights are documented.

# Phase 2
- P2-data → P1-engine. Episode validation and synthetic content in crates/game-engine/src/timeline.rs. License metadata is required. No external quotes or news.
- P2-ledger → P2-data. Integer settlement, event processing, visibility and reports tested in crates/game-engine/tests/timeline.rs. The functional test initially used an incorrect drawdown expectation (one failure). Recomputed peak 1018 and trough 788 give 2259 bps. Test corrected, engine unchanged.
- P2-replay → P2-ledger. apps/mobile/rust/tests/timeline_flow.rs checks both currencies against apps/server. tools/test_timeline.py starts separate processes to verify file recovery. Local workspace passed 50 Rust tests, 22 iOS tooling tests, 4 Python tool tests and 5 repository checks. ARM64 Android engine and wasm32 server library compiled. Self-review on codex/phase2-time-machine.
- Follow-up → Exact screen binding and native app storage, licensed content, then device smoke tests. Existing app UI and release track unchanged.
