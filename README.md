# zipdori
압축은 간단하게, 필요한 파일만 쏙. Windows용 오픈소스 압축 도구, 집도리.

> 아직 개발 중이며 배포된 버전은 없습니다.

## 개발

Rust, Node.js, Visual Studio Build Tools(C++)가 필요합니다.

```powershell
npm install
npm run tauri dev       # 개발 실행 (7-Zip 엔진을 자동으로 내려받음)
cargo test --workspace  # 테스트 (처음이라면 npm run native, npm run build 먼저)
npm run check           # 타입 검사
npm run e2e -- shots    # 실제 앱 화면 테스트, 화면 사진은 shots 폴더
npm run msix            # Microsoft Store 패키지
```

## 라이선스

집도리는 [MIT](LICENSE) 라이선스입니다. 함께 배포하는 `7z.dll`은 [7-Zip](https://www.7-zip.org)의 GNU LGPL과 unRAR 제한 조항을 따릅니다.

[개인정보 처리방침](PRIVACY.md) · [스토어 등록 방법](docs/STORE.md)

문의: [GitHub Issues](https://github.com/milkchan128/zipdori/issues) · [support.mlkc.kr](https://support.mlkc.kr)
