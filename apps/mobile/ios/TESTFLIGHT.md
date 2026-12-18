# 유스핀랩 iOS 검증과 TestFlight 준비

## 자동 검증

`.github/workflows/exact-ios.yml`은 공개 저장소에서 표준 Apple Silicon 러너로 실행한다. 대상은 main 또는 ios/verify-* 브랜치에서 앱이나 해당 워크플로 파일이 바뀌는 push다. 기본 브랜치에 병합한 후에는 수동 실행도 가능하다. 비공개 저장소로 바뀌면 무료 조건이 바뀌므로 실행 전 사용량 설정을 확인한다.

- 저장소 읽기 권한만 사용한다. 결제 대상 대형 러너, 빌드 캐시, 업로드 아티팩트, 배포 키를 사용하지 않는다.
- Exact 소스는 고정된 커밋을 별도 디렉터리로 체크아웃한다. iOS 전용 임시 복제본에서만 터미널 색상 함수 두 개를 조건부 컴파일한다. 원본 파일 해시가 달라지면 작업을 중단하므로 Exact를 올릴 때 이 임시 조치를 재검토한다.
- Rust 엔진과 iOS용 Ibex 결과를 대조하고, 계약 기반 테스트에서 매매·리포트·재시작을 확인한다.
- 새 Pro Max 시뮬레이터를 생성하고 홈 화면에 세 기업의 심볼이 올바른 순서로 그려지는지 캡처를 검사한다. 종료 시 해당 시뮬레이터만 삭제한다.
- 기기용 arm64 실행 파일, 앱 ID, 아이콘, 버전, 개인정보 명세와 미서명 아카이브를 준비한다. CI 종료 시 파일은 폐기되며 실행 로그만 남는다.

## Mac에서 같은 버전 재현

저장소의 `apps/mobile/README.md`에 따라 Exact와 Rust를 설치하고 Apple Silicon Mac에서 실행한다. Xcode 26 이상과 iOS 26 이상 SDK 및 iPhone Pro Max 시뮬레이터가 필요하다. 새 체크아웃 또는 기존 결과가 없는 폴더를 사용한다. 두 번째 명령의 버전과 빌드 번호는 예시이며 기존 App Store Connect 기록과 대조한다.

```sh
cd apps/mobile
python3 -B ios/mac.py simulator
python3 -B ios/mac.py device --version 1.0.0 --build 1.1
```

기기 결과물은 `.exact/device/YouthFinLab.app` 및 `.exact/device/YouthFinLab.xcarchive`다. 미서명 상태로는 기기에 설치하거나 배포할 수 없다. CI에서 수행한 커밋을 기준으로 재현하고 로그와 버전을 대조한다.

## 배포 전 확인

1. Apple Developer 팀과 App Store Connect의 앱 레코드에서 명시적 ID `com.youthfinlab.mobile` 사용 가능 여부를 확인한다. 매번 새 빌드 번호를 사용한다.
2. 앱 이름과 아이콘, iPhone 지원 범위, 개인정보처리방침, 연령 등급, 암호화 수출 규정, 교육용 모의투자 안내를 검토한다. 현재 개인정보 명세는 오프라인 데모와 Exact 이미지 캐시의 자체 파일 시간 및 재시도 간격 계산을 기준으로 한다. 추가 SDK, 분석 또는 서버 연동 시 다시 점검한다.
3. 테스트 담당자 연락처와 피드백 이메일을 등록한다. 서명 권한이 있는 Mac에서 Apple Distribution 인증서와 App Store Connect용 프로비저닝 프로파일을 준비한다. 인증서·프로파일·키는 저장소에 넣지 않는다.
4. 배포 승인을 받은 뒤 별도 단계에서 서명, 앱 유효성 검사, 업로드, Apple 처리 결과와 내부 테스터 설치를 확인한다. 이 워크플로는 서명·업로드를 수행하지 않는다. 외부 테스터는 필요 시 베타 심사를 거친다.

## 베타 소개 초안

가상 자금 1,000만 원을 세 기업에 투자해 금융위기 상황에서 투자 판단에 따라 자산이 어떻게 달라지는지 체험해 보세요. 세 번의 선택이 끝나면 기업별 손익과 선택 이유를 돌아볼 수 있습니다. 가상 시세를 사용하며 앱을 종료하면 기록이 사라집니다.

## 테스트할 내용

- 새싹테크 차트를 눌러 과거 주가를 보고 오늘 가격으로 200주를 매수합니다. 체결 안내와 남은 현금 800만 원을 확인합니다.
- 첫 선택을 마친 뒤 새싹테크를 전량 매도합니다. 추가 거래 없이 마지막 선택까지 진행하면 자산은 1,018만 원, 새싹테크 누적 손익은 18만 원입니다.
- 다시 시작하면 보유 수량이 0주로 초기화되는지 확인합니다. 작은 화면과 다크 모드에서 차트, 주문 금액, 하단 버튼이 잘 보이는지 확인합니다.

[GitHub Actions 요금](https://docs.github.com/en/billing/concepts/product-billing/github-actions) · [Apple 제출 기준](https://developer.apple.com/support/upcoming-requirements/) · [Apple API 사용 사유](https://developer.apple.com/documentation/bundleresources/app-privacy-configuration/nsprivacyaccessedapitypes/nsprivacyaccessedapitype) · [빌드 업로드](https://developer.apple.com/help/app-store-connect/manage-builds/upload-builds/)
