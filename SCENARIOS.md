# 미국 주간 투자 시나리오

홈의 실제 주가로 투자하기에서 연초의 기술주, 봄의 변동성, 실적 시즌, 초여름의 선택을 고른다. 제목은 게임용 편집이다. 실제 기업 뉴스나 실적 발표일을 의미하지 않는다. 2011년 1월 7일부터 6월 24일까지 25개의 주간 관측일을 6주씩 4회차로 나누며 앞 회차의 마지막 관측일은 다음 회차의 최초 관측일이다.

100달러로 시작한다. 현재까지의 종가를 보고 INTC, MSFT, 현금 중 하나를 선택한다. 다음 주 시가에 1주 매수하고 같은 주 종가에 판다. 현금은 손익 0이다. 이자, 수수료, 세금, 환전, 배당이 없는 가격 게임이다. 최대 하락액은 주말 정산 자산의 이전 최고점 기준이다. 비교 전략은 매주 인텔 1주를 동일 규칙으로 거래한다. 주중 가격이나 실제 체결 가능성을 재현하지 않는다.

Android와 iOS 설치형 앱에서는 회차별로 선택 기록을 저장한다. 같은 회차를 열면 이어서 진행한다. 이전 글로벌 계좌와 분리하며, 초기화는 회차 안에서 확인 후 실행한다. 일반 Exact 미리보기는 세션 전용이다. 사건 구분은 opening, rise, fall, flat, cash이며 새 주가 확정되면 손익 막대와 진행선을 움직이고 금액을 공개한다. 시장 요약은 시가와 종가로 만든 문장이다. 실제 기사 인용은 없다. 결과 화면에서 6주 선택을 다시 볼 수 있다.

## Phase 3.5

회차별로 선택 문자열과 시세를 묶어 SHA-256을 계산하고 임시 파일을 교체한다. 체크섬은 손상 감지에 사용하며 계정 인증을 제공하지 않는다. ~ 접두어는 불러오기, @는 저장하지 않는 재생 전용 요청이다. 장치 저장이 실패하면 화면 상태를 확인한다. 모션 생략 설정은 세션에만 적용한다.

주간 손익은 0을 중심으로 위아래에 표시하며 보이는 손익 절댓값의 최댓값과 40센트 중 큰 값을 축 범위로 쓴다. 시작 100달러보다 높으면 별 2개, 여기에 비교 전략까지 이기면 3개, 그 밖의 완주는 1개다. 연출은 정산을 다시 호출하지 않는다.

## 데이터와 재사용 조건

Michael Brown (2013), [Dow Jones Index](https://doi.org/10.24432/C5788V), UCI Machine Learning Repository, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). 원본에서 INTC와 MSFT의 날짜, 시가와 종가만 선별하고 정수 센트로 변환했다. 동일 출처와 변경 사항, 라이선스 링크를 배포 시 유지한다. 데이터에는 추가적인 이용 제한을 부과하지 않는다. 원본 ZIP 및 CSV는 Git에서 제외한다.

## 재생성 검증

저장소 루트에서 실행한다. 다운로드 해시가 바뀌면 데이터와 이용 조건을 다시 검토한다.

```bash
set -eu
mkdir -p data
curl -fsSL https://archive.ics.uci.edu/static/public/312/dow+jones+index.zip -o data/uci312.zip
echo '08ad8e30915f071b46f6f5bef2b1ccdfe70aacfa31aee116117048ad2adec0bf  data/uci312.zip' | sha256sum -c -
unzip -p data/uci312.zip dow_jones_index.data > data/uci312.csv
cargo run --locked -qp game-engine --example import_uci < data/uci312.csv > data/check.rs
rustfmt --edition 2024 data/check.rs
diff --strip-trailing-cr crates/game-engine/src/weeks.rs data/check.rs
```
