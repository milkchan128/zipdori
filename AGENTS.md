## Development Map

### Structure
```
crates/sevenzip/        # Safe Rust wrapper around 7z.dll (no UI)
├─ src/ffi.rs           # 7-Zip COM interfaces, PROPVARIANT
├─ src/extract.rs       # Open, list, extract
├─ src/create.rs        # Create ZIP/7Z
├─ src/path.rs          # Untrusted path sanitizing, unique names
└─ examples/zd.rs       # Engine check without UI
src-tauri/src/
├─ main.rs              # Arguments, window, Tauri commands
├─ job.rs               # Background job and its status
└─ bench.rs             # Startup timing (feature `bench`)
src/                    # Svelte UI
scripts/fetch-7zip.ps1  # Downloads pinned 7-Zip to vendor/ (not committed)
scripts/bench-startup.ps1 # Startup time and memory
docs/SPEC.md            # Agreed 1.0.0 scope and behavior
```

### Flow
Explorer/CLI args → main.rs → job thread → sevenzip → 7z.dll
UI polls `job_status` → Progress → window

### Dependencies
- 7-Zip 26.06 `7z.dll`: compression engine
- Tauri 2 + WebView2: window
- Svelte 5 + Vite: UI

### Decisions & Constraints
- Start the job before creating the window; never wait for UI
- Extracted paths must go through `path::sanitize`
- Never overwrite files silently; use `create_unique`
- Method order in ffi.rs must match 7-Zip's IArchive.h
- ZIP passwords: printable ASCII only (7-Zip limit)
- Keep `windows` crate on Tauri's version (0.61)
