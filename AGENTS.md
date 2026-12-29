## Development Map

### Structure
```
crates/sevenzip/        # Safe Rust wrapper around 7z.dll (no UI)
├─ src/ffi.rs           # 7-Zip COM interfaces, PROPVARIANT
├─ src/extract.rs       # Open, list, extract, conflicts, split files
├─ src/create.rs        # Create ZIP/7Z/TAR.GZ
├─ src/encoding.rs      # Old Korean ZIP file names
└─ src/path.rs          # Untrusted path sanitizing, unique names
crates/common/          # File types, menu CLSID, UI language
crates/shell-menu/      # Explorer menu DLL (IExplorerCommand)
src-tauri/src/
├─ main.rs, cli.rs      # Entry, arguments
├─ commands.rs          # Tauri commands for the UI
├─ job.rs               # Job queue: extract, compress, cancel, ask
├─ browse.rs, drag.rs   # Archive browsing, drag out to Explorer
├─ settings.rs          # %APPDATA%/zipdori/settings.json
├─ register.rs          # Installer build registry (HKLM)
└─ update.rs            # Auto update (not in feature `store`)
src/views/, src/lib/    # Svelte screens; shared state, i18n, components
packaging/              # MSIX manifest, Store identity, tiles
scripts/                # Engine download, version, release, MSIX, tests
.github/workflows/      # ci.yml; release.yml (tag → draft release)
docs/SPEC.md, STORE.md  # Agreed scope; Store submission steps
```

### Flow
Explorer menu DLL → `zipdori.exe <verb> --list <file>` → cli → job → sevenzip → 7z.dll
UI (src/lib/api.ts) → commands → job / browse → events and polling → UI
Tag → release.yml → installer + latest.json (draft), MSIX artifact

### Dependencies
- 7-Zip 26.06 `7z.dll`: compression engine
- Tauri 2 + WebView2: window, updater, NSIS installer
- Svelte 5 + Vite: UI

### Decisions & Constraints
- Start the job before creating the window; never wait for UI
- Extracted paths must go through `path::sanitize`
- Never overwrite files silently
- Method order in ffi.rs must match 7-Zip's IArchive.h
- ZIP passwords: printable ASCII only (7-Zip limit)
- Installer stays per-machine: Explorer can ignore HKCU shell extensions
- Menu DLL only launches the app; no archive work inside Explorer
- `MENU_CLSID` must match packaging/AppxManifest.xml
- Never change the updater public key; old versions would stop updating
- Change versions only with `scripts/version.mjs`
- Keep `windows` crate on Tauri's version (0.61)
