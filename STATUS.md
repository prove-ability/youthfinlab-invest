# Phase 1
- P1-engine → crates/game-engine and apps/server. Acceptance requires replay parity, invalid input coverage and wasm32 compilation. Local Rust suite passed 28 tests, including engine and server. wasm32 library built.
- P1-mobile → P1-engine + apps/mobile. Preserve com.youthfinlab.mobile. Local iOS tooling passed 22 unit tests. Require Android APK parity and macOS simulator evidence separately.
- P1-CI → P1-mobile + tools/check.py. Use read-only Actions on standard runners. See the Actions run for each revision. Direct initial import, no PR. Self-review only.
- Android build.producer-unavailable (1) with implicit SDK. Check explicit SDK discovery before packaging.
- P2 depends on P1. No real price data until commercial and offline distribution rights are documented.
