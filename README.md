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
