# YouthFinLab Invest

투자 타임머신을 위한 독립 모노레포. 현재 실행되는 에피소드는 가상 3종목을 쓰는 오프라인 연습 게임이다. 실거래, 실제 과거 일봉, 계정 및 네트워크 서비스는 제공하지 않는다.

## 빌드와 검증

저장소 루트에서 Python 3.9+, Git, rustup으로 실행한다. Exact는 저장소와 같은 상위 폴더의 work/exact에 둔다. 기존 SDK가 있다면 커밋을 먼저 확인한다.

~~~sh
git clone https://github.com/expo/exact.git ../work/exact
git -C ../work/exact checkout --detach 85165bccea6c3f0641b45168215ca7f9f8ae5ff4
rustup toolchain install 1.100.1 --profile minimal --target wasm32-unknown-unknown
python3 -B tools/check.py
cargo test --locked --workspace --all-targets
cargo build --locked -p invest-server --target wasm32-unknown-unknown
~~~

[Android와 iOS 빌드](apps/mobile/README.md) · [Mac 검증](apps/mobile/ios/TESTFLIGHT.md) · [검증 기록](STATUS.md)

## 구성

- apps/mobile은 Exact UI와 네이티브 호스트를 포함한다. Android 앱 ID와 iOS 번들 ID는 com.youthfinlab.mobile이다.
- crates/game-engine은 연습 시장의 거래와 결산을 재현한다. 모바일의 Ibex 실행 결과는 Rust 테스트로 대조한다.
- apps/server는 동일한 엔진을 쓰는 Rust 라이브러리다. 입력 길이와 종료 조건을 검사한다. 인증, 부정행위 방지, HTTP 서버는 구현 전이다.
- 기존 플랫폼 공개 브랜치의 모바일 소스 92faebc를 바탕으로 분리했다. 배포 키, 운영 설정, 실제 시세 파일은 저장소 밖에서 관리한다.

별도 오픈소스 이용허락은 부여하지 않았다. 외부 의존성에는 각 프로젝트의 라이선스가 적용된다.

## Android 패키지 검증

소스 빌드용 Exact CLI는 컴파일 당시 SDK 폴더의 android/hybrid/build.sh를 사용한다. SDK 경로가 바뀌었다면 고정한 SDK 루트에서 cargo +1.100.1 build --locked --bin exact로 다시 만들고 해당 실행 파일을 PATH에 넣는다. SDK에 필요한 의존성을 미리 받고 앱의 [빌드 절차](apps/mobile/README.md)를 따른다. Android Build Tools의 apksigner와 aapt2가 PATH에 있어야 한다.

~~~sh
python3 -B -m unittest discover -s tools
python3 -B tools/verify_apk.py /path/to/app.apk
~~~

APK 검사는 패키지의 서명 유효성, 앱 ID, ARM64 라이브러리를 확인하고 실제 Ibex 바이트코드를 추출해 매매와 차트 동작을 Rust와 비교한다. 테스트 서명도 통과한다. Play 업로드 키의 지문 검증과 기기 화면 검증은 별도다.

## Phase 2 투자 타임머신

위에서 지정한 Exact SDK와 Rust를 준비한 뒤 아래 명령으로 6거래일 연습 게임을 실행한다. 모바일 홈에는 글로벌 타임머신이 열리며 기존 연습 게임도 선택할 수 있다. 타임머신은 Rust 실행 예제와 모바일 라이브러리의 open_timeline 진입점에서 사용할 수 있다.

~~~sh
cargo run --locked -p game-engine --example time_machine -- krw
cargo run --locked -p game-engine --example time_machine -- usd
~~~

두 가상 종목 중 A를 4주, B를 3주 매수하는 예시다. 한 줄씩 입력한다.

~~~text
buy A 4
buy B 3
next
next
next
sell A 2
next
next
~~~

정상 종료 시 초기 100,000원에서 87,800원으로 바뀐다. 달러 모드의 금액은 센트 단위로 표시한다. 명령을 처리할 때마다 작업 폴더에 practice-krw.save 또는 practice-usd.save를 기록한다. quit 후 같은 명령으로 실행하면 이어진다. 새 게임은 기존 저장 파일을 다른 이름으로 보관한 뒤 시작한다. 동시 실행은 지원하지 않는다. 저장 중 중단으로 .save.tmp 파일이 남았다면 원본과 임시 파일을 각각 보관하고 복구 상태를 확인한다.

### 데이터 및 정산 규칙

- [Episode와 Day](crates/game-engine/src/timeline.rs)의 JSON 직렬화가 입력 규격이다. 한 에피소드에는 한 통화만 사용한다. symbols 순서와 매일의 quotes 순서는 같아야 한다. 날짜는 YYYYMMDD 정수다. 거래일 목록은 공급자가 지정한다. 휴장일을 임의로 채우지 않는다.
- visible()은 현재까지의 일봉과 뉴스만 반환한다. 사용자가 기기에서 원본을 읽는 행위까지 차단하지는 않는다.
- 정수 주식만 거래하며 현재 종가를 사용한다. 수수료, 세금, 환전, 거래량 제한은 적용하지 않는다. 마지막 거래일에는 결과만 조회한다.
- 다음 날짜에 진입할 때 직전 보유량 기준으로 이벤트를 처리한다. 하루 종목별 이벤트는 하나다. 수정주가에 이벤트를 추가할 수 없다. 단주는 해당 일자 종가로 현금 정산한다. 상장폐지는 지정한 보상 단가로 청산하며 이후 일봉은 null이다.
- 평균단가는 표시 시 내림한다. 부분 매도는 남은 취득원가를 비례 배분하고 마지막 매도에 잔여 원가를 반영한다. 배당은 실현손익과 분리한다. 수익률과 최대 낙폭의 단위는 0.01%p이며 나눗셈은 0 방향으로 절삭한다.
- 저장 버전 1은 에피소드 해시와 수락한 명령을 기록한다. SHA-256은 손상 검출용이다. 서버는 신뢰하는 에피소드를 사용해 모든 명령을 재실행하고 완료된 게임만 정산한다. 사용자 인증 및 랭킹용 위변조 방지는 추후 과제다.
- 권리 메타데이터의 출처, 근거, 표시문과 상업 이용·재배포·오프라인·시뮬레이션 허용 플래그를 검사한다. 이 검사는 실제 권리 확인을 대체하지 않는다. 실제 시세는 별도 검토 후 도입한다.

### 검증 명령

~~~sh
cargo test --locked --workspace --all-targets
cargo build --locked -p game-engine --example time_machine
TIMELINE_BIN=target/debug/examples/time_machine python3 -B -m unittest discover -s tools
cargo clippy --locked -p game-engine -p invest-server --all-targets --no-deps -- -D warnings
~~~

TIMELINE_BIN은 실행 파일 경로다. 다른 Cargo 출력 경로를 사용하는 경우 해당 경로로 조정한다.

## Phase 2.1 글로벌 자산과 환율

[미국 연방준비제도 이사회 H.10](https://www.federalreserve.gov/releases/h10/hist/default.htm)의 뉴욕 정오 원·달러 기준값을 사용한다. 한국과 미국의 가상 종목을 하나의 원화 계좌에서 매매한다. 모바일과 아래 Rust 예제로 실행할 수 있다. 모바일은 해당 회차에 필요한 19개 관측값만 포함한다. 원본 및 전체 변환 파일은 Git에서 제외한다.

~~~sh
# 저장소 루트에서 Python 3, curl, 앞에서 지정한 SDK와 Rust 사용
python3 -B tools/fetch_fed.py
cargo run --locked -p game-engine --example global
cargo test --locked --workspace --all-targets -- --include-ignored
~~~

### 출처와 재현

Board of Governors of the Federal Reserve System (US), Foreign Exchange Rates – H.10, South Korean Won per U.S. Dollar. [1981–1989](https://www.federalreserve.gov/releases/h10/hist/dat89_ko.htm) · [1990–1999](https://www.federalreserve.gov/releases/h10/hist/dat96_ko.htm) · [2000년 이후](https://www.federalreserve.gov/releases/h10/hist/dat00_ko.htm) · [출처 표시 안내](https://www.federalreserve.gov/disclaimer.htm)

- 1981-04-13부터 2026-12-11까지 11,915행에서 ND 503행을 제외한 11,412건을 저장한다. 원본 HTML의 가변 요소는 비교하지 않는다. 정규화 결과 SHA-256은 20b303310ae20213dbe92cf1c41af3adf56867808f1064c5eb18e90e521f7203 이다.
- tools/fetch_fed.py가 원본 세 표를 임시 경로에 다운로드한다. [Rust 변환기](crates/game-engine/examples/import_fed.rs)가 날짜, 순서, 값의 정밀도, 표본, 해시를 검증한 뒤 data/fed.bin을 교체한다. 8바이트 레코드는 YYYYMMDD와 원/달러 × 10,000을 각각 little-endian u32로 기록한다. 자료 변경 시 자동 승인하지 않는다.
- 공개 CI는 외부 자료 없이 재현 가능한 테스트를 실행한다. 위 --include-ignored 명령은 실제 연준 파일을 읽는 통합 테스트도 포함한다. YFL_FED로 다른 경로를 지정할 수 있다. 날짜 범위 변경 시 해시와 상한, 회귀 테스트를 검토한다.

### 시뮬레이션 규칙

- [Global](crates/game-engine/src/timeline/global.rs)은 한국 에피소드 원금으로 시작한다. 미국 에피소드의 초기 현금은 무시한다. 각 시장은 자체 거래일에만 전진한다. 같은 날짜에 서울 종가 → 미국 종가 순이다. 마지막 종가는 결과 조회 전용이다. 시장이 닫혀 있으면 해당 종목을 거래할 수 없다.
- 뉴욕 정오 관측값은 서울 마감에는 전날까지, 미국 마감에는 당일까지 사용한다. 관측일 기준의 역사 재현이다. 당시 연준의 실제 발표 시각이나 증권사 체결 환율을 복원하지 않는다. 결측에는 직전 관측치를 최대 7일간 적용하고 그 이상은 세션 생성을 거부한다.
- 원화 지갑은 원, 달러 지갑과 BuyUsd 및 SellUsd 주문은 센트다. 달러 매수 원금과 수수료는 원 단위 올림, 달러 매도 대금과 평가액은 내림이다. 수수료율 범위는 0~1,000bp다. 예제에서는 10bp를 쓴다. 자동 환전은 부족한 달러만 채운다. 매도 대금은 해당 통화로 유지한다.
- 환율 기여분은 직전 달러 자산 전체를 새 환율로 먼저 재평가한 차액이다. 이후 가격 변동과 배당을 새 환율로 반영한다. 총손익 = 국내 주식 + 미국 주식 + 배당 + 환율 효과 − 수수료 − 환전 반올림 손실. 환율 효과에는 보유 현금과 주식의 미실현분도 포함한다.
- [모바일 어댑터](apps/mobile/rust/src/lib.rs)의 open_global과 [서버](apps/server/src/lib.rs)의 settle_global은 검증한 동일 스냅샷을 입력받는다. 이전 단일 통화 세션은 그대로 유지한다. 글로벌 저장 기록에는 두 에피소드와 적용 환율, 수수료 정책의 해시를 포함한다. 서버는 완료한 기록만 정산한다.

## Phase 3

[미국 주간 투자 시나리오와 원본 재현 절차](SCENARIOS.md) · Michael Brown (2013), Dow Jones Index, UCI, CC BY 4.0. 인텔과 마이크로소프트의 주간 시가·종가를 선별해 센트로 변환했다.
