# 유스핀랩 금융위기 체험 · Exact 3

## 투자 타임머신

10만 원으로 시작한다. 2024년 3월 7일부터 14일까지 한국장과 미국장 순서로 12번 판단한다. 주가는 가상이며 환율은 연준 H.10의 관측일 기준이다. 실제 공표 시각을 재현하지 않는다. 환전 수수료는 0.1%다.

Rust의 desk와 native 모듈이 주문 미리보기, 체결, 환산, 결산을 처리한다. Android와 iOS 전용 빌드는 별도 Exact 복사본에 이 모듈을 연결한다. 앱 전용 폴더에 주문 로그와 엔진 기록을 함께 저장하며 복원 시 재계산한다. 일반 Exact 실행은 세션 전용 Ibex 구현을 사용한다. 두 경로의 응답은 mobile_parity에서 비교한다. 이벤트 연출은 app.contract의 cueId와 played를 사용하고 애니메이션 완료에 거래 처리를 의존시키지 않는다.

## 기존 금융위기 체험

홈 하단에서 연다. 가상 자금 1,000만 원으로 100주 단위로 수량을 정해 사고팔며 세 번의 판단을 기록한다. 시세는 수업과 분리된 공개 연습 데이터다. 진행 기록은 메모리에만 저장한다.

종목을 누르면 오늘까지 8거래일의 가상 종가가 표시된다. 선 그래프에서 원하는 거래일을 누르면 해당 가격을 확인할 수 있다. 주문은 항상 오늘 가격으로 확정한다. 주문 금액과 거래 후 현금을 확인하고 확정 버튼을 누른다. 돌아가면 미체결 주문은 취소된다.

체결 시 하단에 확인 표시가 나타나며, 세 번의 선택 후 주식 평가액과 종목별 누적 손익을 확인할 수 있다. 각 기간에 보유한 주식 수에 다음 시세와의 차이를 곱해 합산하므로 이미 매도한 종목의 손익도 남는다.

종목 심볼과 8거래일 차트는 Rust 예제 `art`로 미리 생성한다. 시세가 바뀌면 아래 생성 명령을 다시 실행하고 `assets/`도 함께 갱신한다. 차트는 7,000~11,000원 범위에서 144 높이로 그리며, 범위 변경 시 `app.contract`의 선택선 좌표도 함께 조정한다.

## 재현 환경

- Exact 소스 리비전 `85165bccea6c3f0641b45168215ca7f9f8ae5ff4`, Rust 1.100.1
- Cargo의 상대 경로는 저장소와 나란히 있는 `work/exact`를 가리킨다. 새 환경에서 저장소 루트 기준으로 다음과 같이 준비한다.

```sh
git clone https://github.com/expo/exact.git ../work/exact
git -C ../work/exact checkout --detach 85165bccea6c3f0641b45168215ca7f9f8ae5ff4
```

해당 리비전의 Exact CLI와 TS 빌드 도구를 사용한다. `EXACT_TS_TOOLS_DIR`에는 `bin/exact-ts-build`, `bin/esbuild` 0.28.2, `lib/tsc` 7.0.2와 기본 타입 선언이 필요하다.

## 변경 후 검증과 빌드

```sh
cd apps/mobile
cargo +1.100.1 run --manifest-path rust/Cargo.toml --locked --example art
cargo +1.100.1 test --manifest-path rust/Cargo.toml --locked --all-targets
cargo +1.100.1 run --manifest-path rust/Cargo.toml --locked --example package
exact check --strict
python3 -B build_android.py /tmp/invest-apk
exact build ios --profile app-drop --plan
```

`rust/src/game.rs`에서 거래와 손익을 계산하고 `rust/src/lib.rs`에서 화면 데이터를 구성한다. Exact의 모바일 호스트는 앱 데이터 호출에 Ibex 바이트코드를 요구한다. 패키징 시 Rust가 시세, 종목별 가격 변화, 뉴스와 표시 문구를 `rust/mobile.ts`와 결합한다. 실제 기기에서는 이 모듈이 거래 기록을 재생한다. 생성된 `app.ts`는 직접 편집하지 않는다. 거래 규칙을 바꾸면 Rust와 모바일 구현 양쪽을 갱신한다.

테스트는 Exact CoreEngine에서 시작, 매매, 선택 이유, 정산, 재시작을 확인한다. 패키징 명령은 Ibex 실행 결과를 Rust와 10개 기록에서 대조한 후에만 `app.ts`를 쓴다. 차트, 거래 가능 수량, 정산 대조는 `rust/tests/mobile_parity.rs`에서 수행한다. 실제 APK의 `assets/app.ibc`를 추출하고 `YFL_IBC`에 절대 경로를 지정하면 같은 테스트로 배포물을 검사할 수 있다. 각 플랫폼의 실기기 검증은 별도로 수행한다. Android에는 ARM64 타깃, JDK, Android SDK·NDK와 Kotlin이 필요하다. iOS 기기용 서명과 빌드에는 Xcode가 있는 Mac 또는 구성된 원격 호스트가 필요하다.

## iOS 전용 네이티브 호스트

`ios/host.py`가 Exact의 앱별 Apple Core 빌드를 사용한다. 기본 dev-device 호스트에는 이미지 로더가 없다. 독립 Core 빌드에서는 계약의 image 노드가 Swift 이미지 로더를 선택하고, Rust 패키저가 생성한 app.ibc가 Ibex 실행기를 선택한다. 임시 폴더의 app.json에서만 rust 등록을 제거해 데이터 공급자 중복을 막는다. 원본 app.json과 Android 빌드는 그대로 유지한다.

소스 압축 파일을 사용하는 경우 압축을 푼 폴더에 invest/apps/mobile와 work/exact가 나란히 위치하도록 위 리비전의 SDK를 준비한다. 아래 명령은 invest/apps/mobile에서 실행한다. Python 3.9 이상과 Rust 1.100.1이 필요하다. 네이티브 빌드는 Apple Silicon Mac, Xcode, iOS SDK 및 해당 시뮬레이터 런타임이 필요하다. 이 경로는 미리 생성한 Ibex를 사용하므로 별도 TS 도구가 필요 없다.

```sh
python3 -B ios/host.py check
rustup target add --toolchain 1.100.1 aarch64-apple-ios-sim aarch64-apple-ios wasm32-unknown-unknown
xcrun simctl list devices available
python3 -B ios/host.py simulator --out .exact/sim/YouthFinLab.app --udid "$SIMULATOR_UDID"
python3 -B ios/host.py device --out .exact/device/YouthFinLab.app
```

출력 경로는 매번 새 경로를 사용한다. SIMULATOR_UDID에 표준 글자 크기의 iPhone 15 이상 일반 화면 크기 시뮬레이터 ID를 지정하면 설치 및 실행 후 홈 화면 PNG에서 기업 심볼 세 개를 검사한다. 작은 화면이나 큰 글자 설정에서는 일부 심볼이 스크롤 아래에 위치할 수 있다. --udid 생략 시 시뮬레이터용 빌드와 번들 검증까지만 수행한다. 기기용 결과물은 미서명 .app이다. 실제 설치에는 com.youthfinlab.mobile에 맞는 개발 프로파일과 Apple 인증서가 필요하다.

check는 호스트 단위 테스트, Rust 전체 테스트, iOS용으로 생성한 바이트코드 대조를 수행한다. 네이티브 빌드는 hello.plan, 12개 PNG, app.ibc를 검사하고 번들에서 읽은 모듈로 대조 테스트를 반복한다. 시뮬레이터에서는 차트 날짜 선택, 주문, 체결 표시, 세 번의 선택 후 리포트와 재시작도 직접 확인한다. 새싹테크 200주를 첫날 매수하고 다음 날 전량 매도하면 최종 자산은 10,180,000원이다.

[Mac 자동 검증 및 TestFlight 배포 준비](ios/TESTFLIGHT.md)
