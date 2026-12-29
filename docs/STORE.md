# Microsoft Store 등록

집도리는 MSIX로 등록합니다. 서명은 스토어가 하므로 인증서를 살 필요가 없습니다.

## 1. 개발자 계정 (한 번만)

1. <https://storedeveloper.microsoft.com>에서 **Get started for free**를 누릅니다. 무료 등록은 이 주소에서 시작해야 합니다.
2. **Individual developer**(개인)를 고르고 개인 Microsoft 계정으로 로그인합니다. 사업자등록은 필요 없습니다.
3. 휴대전화로 신분증과 얼굴을 촬영해 본인 확인을 합니다.
4. **Go to Partner Center dashboard**를 누릅니다. **Apps & Games**가 안 보이면 5분쯤 뒤 <https://aka.ms/submitwindowsapp>을 엽니다.

개인 계정은 나중에 회사 계정으로 바꿀 수 없습니다.

## 2. 이름 예약

**New product → MSIX or PWA app**에서 `집도리`를 입력하고 **Check availability → Reserve product name**을 누릅니다. 예약은 3개월 뒤 풀리므로 제출이 가까울 때 합니다.

## 3. 패키지 만들기

**Product management → Product identity**의 값을 `packaging/store.json`에 옮깁니다.

| Partner Center | store.json |
|---|---|
| `Package/Identity/Name` | `name` |
| `Package/Identity/Publisher` | `publisher` |
| `PublisherDisplayName` | `publisherDisplayName` |

`displayName`은 예약한 이름과 같아야 합니다. 그다음 `npm run msix`를 실행하면 `dist-store/`에 `.msix`가 생깁니다.

## 4. 첫 제출

| 항목 | 넣을 내용 |
|---|---|
| 가격 및 시장 | 무료, 배포할 국가 |
| 속성 | 유틸리티 계열 범주, 지원 주소 `https://support.mlkc.kr` |
| 개인정보 처리방침 | `https://github.com/milkchan128/zipdori/blob/main/PRIVACY.md` |
| 연령 등급 | 설문에 사실대로 답변 |
| 패키지 | `dist-store/`의 `.msix` |
| 스토어 목록 | 한국어 설명, 화면 사진 1장 이상(4장 이상 권장, 1366×768 이상 PNG). `npm run e2e -- dist-store/screenshots`로 만든 1640×1160 사진을 씁니다. `settings.png`에는 스토어판에 없는 자동 업데이트 항목이 있으니 빼세요 |
| `runFullTrust` 사유 | 아래 문장 |

> Zipdori is a desktop (Win32) file archiver. It needs runFullTrust to read and write the files and folders the user selects, load the 7-Zip engine, and add commands to the File Explorer context menu.

**Submit**을 누르면 심사가 시작됩니다. 문제가 있으면 Partner Center에 사유가 표시됩니다.

## 5. 새 버전

GitHub 릴리즈 작업의 `store-package`를 내려받아 새 제출에 올립니다. 신원 값이 들어간 `store.json`이 먼저 커밋되어 있어야 합니다.

등록 절차 문의: storesupport@service.microsoft.com
