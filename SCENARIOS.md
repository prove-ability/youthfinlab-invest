# 미국 주간 투자 시나리오

홈의 실제 주가로 투자하기에서 연초의 기술주, 봄의 변동성, 실적 시즌, 초여름의 선택을 고른다. 제목은 게임용 편집이다. 실제 기업 뉴스나 실적 발표일을 의미하지 않는다. 2011년 1월 7일부터 6월 24일까지 25개의 주간 관측일을 6주씩 4회차로 나누며 앞 회차의 마지막 관측일은 다음 회차의 최초 관측일이다.

100달러로 시작한다. 현재까지의 종가를 보고 INTC, MSFT, 현금 중 하나를 선택한다. 다음 주 시가에 1주 매수하고 같은 주 종가에 판다. 현금은 손익 0이다. 이자, 수수료, 세금, 환전, 배당이 없는 가격 게임이다. 최대 하락액은 주말 정산 자산의 이전 최고점 기준이다. 비교 전략은 매주 인텔 1주를 동일 규칙으로 거래한다. 주중 가격이나 실제 체결 가능성을 재현하지 않는다.

독립 세션으로 실행한다. 기존 자동 저장 계좌에는 영향을 주지 않는다. 회차를 다시 선택하면 초기화된다. 사건 구분은 opening, rise, fall, flat, cash이며 weeklyCue에 회차와 선택 기록이 결합된다. 연출은 정산을 다시 호출하지 않는다.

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
