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

# Phase 2.1
- FX-source → P2-data. tools/fetch_fed.py and Rust import_fed normalized the three Board H.10 archives twice with matching output, 11,412 fixes. Initial DDP request was empty, archive filename guesses returned 404, and urllib received HTTP 403 once. Resolved via the official index links and curl. Only local snapshot in ignored data/fed.bin.
- FX-ledger → FX-source + P2-ledger. timeline/fx.rs and timeline/global.rs share execution with the single-market account. tests/global.rs checks fees, cross-market dates, atomicity, replay and reconciliation. Clippy style findings resolved and rerun clean.
- FX-replay → FX-ledger + P2-replay. apps/mobile/rust/tests/global_flow.rs checks pinned data and trusted server replay. Local acceptance on codex/phase21-global-fx passed 72 Rust including live archive fixture, 22 iOS tool tests, 4 Python tests and 5 repository checks. Android ARM64 engine and wasm32 server libraries compiled. Self-review. No native UI change or release.

# Phase 2.5
- Mobile desk → FX-replay + Exact. The installed app uses a disposable SDK copy with Rust desk execution and validated local saves. The portable Ibex fallback is session-only. Only the 19 H.10 episode observations ship. Equity prices are simulated.
- Event UI → desk. Stable event keys separate presentation from settlement. Verify future effects with repeat taps and a cold start.
- Evidence → Exact strict passed. 84 Rust tests including H.10 comparison and native/Ibex full journeys at three widths, 22 Apple tool tests and 4 Python tests passed locally. Android first build lost progress on process death, prompting the Rust save bridge. Recheck packaged host persistence and iOS simulator before distribution.
- Follow-up → Android ARM translation did not receive the environment path. Added a profile-aware, UID-checked fallback. On the API 34 emulator, bought one 10,000 KRW share, force-stopped and reopened. Observed 1 share, 90,000 KRW cash and automatic storage. Emulator System UI repeatedly stalled under software translation, so use a physical device for performance checks.
- Final local checks → 84 Rust, 27 Python, clean Clippy, 18 mobile tests rerun against extracted APK bytecode and a save-bridge packaging check. Mac run 50291738787 on 3a66f2f passed iPhone simulator launch, home rendering and unsigned device validation. Android path follow-up does not change the Apple file path. Next verify persistence on iOS hardware and choreograph events. No store release.

# Phase 3
- Historical source → UCI 312 (CC BY 4.0). Pinned the archive digest and verified byte-for-byte regeneration of 25 weekly observations for two stocks. Only transformed cents and attribution ship. See SCENARIOS.md.
- Weekly scenarios → historical source. Four independent six-decision paths use next-week open to close. USD session only. Avoid future labels and isolate practice saves.
- Mobile → scenario replay. Exact initially flagged state navigation once. Named screen predicates resolved strict checks. Local 92 Rust tests including exhaustive 2,916 terminal paths, 27 Python tests, clean Clippy. 20 tests repeated against extracted APK bytecode. Next check emulator flows and Apple host. Self-review.
- Device evidence b7e3ef3 → Android API 34, test key. One signature conflict resolved by reinstall on the disposable AVD. System UI stalled during software boot and an early tap was missed. After relaunch, chapter 0 with imcccc reached 2011-02-18 and matched Rust ($100.23, benchmark $101.25, drawdown $0.14). Linux 50298223790 and Mac 50298223196 passed including simulator home and unsigned device packaging. No iOS trade walkthrough or store upload. Next check a physical device and review more licensed periods.

# Phase 3.5
- Weekly checkpoint → scenario. Versioned SHA-256 over selected source window and choices, atomic private files per chapter. Restore by replay, explicit reset after corruption, independent practice save.
- Reveal → checkpoint. The Exact clock drives the signed weekly chart after Rust settlement. Separate read-only recap requests, optional skip, weekly summaries and completion ratings. Session-only portable preview.
- Evidence → 97 Rust including all paths, clock, resume, corruption and replay, 28 Python, strict Exact and Clippy passed. 23 mobile checks repeated against packaged Ibex. Next validate native hosts. Self-review.
- Android API 34 software emulator. Boot services restarted and a verification timeout resolved after boot. System UI repeatedly stalled. Confirmed signed bar reveal, force-stop and restoration at $100.37, next choice $100.23, then imimcc $100.66, two stars, weekly replay including flat MSFT. Performance needs hardware. Linux CI 50304249160 passed. Mac runner unavailable twice (50304247139), added a manual standard macOS 15/Xcode 26.3 fallback.
- Resolved CI runner capacity on the alternative standard Mac. Run 50309783296 passed simulator launch, home check and unsigned device build. Linux 50309786746 passed. Next validate timing and weekly recovery on physical phones. No store release.

# Phase 4
- Story → weekly replay. 28 Rust-rendered indexed close prefixes, reveal mask, signed shock threshold and missions. Rust PCM writer and private per-commit signal to Kotlin and Swift. No vibration permission required.
- Adapter → story. One parity mismatch on failed mission when the preview used a cash-only outcome. Resolved by evaluating the player's actual result. One chart compilation failure from RGB vs RGBA resolved with a local paint helper.
- Evidence → strict check, Clippy, 104 Rust, 28 Python and 25 packaged mobile tests passed. Next verify Android flow and Apple build. Self-review.
- Native evidence on 47c06c9 → Linux 50318203102 and Mac 50318202876 passed including iPhone simulator home and unsigned build. First AVD offline, restarted with two virtual CPUs. Android API 34 software emulator experienced System UI delays. Finished chapter 3 at $104.13 and chapter 4 at $99.12, verified both shock headlines and final profiles. Android InvestCue logged accepted haptics and AudioTrack playback for codes 4 and 5. Check physical sound, haptic feel, animation cadence and iOS story walkthrough on devices before distribution. No release.
