I have created the following plan after thorough exploration and analysis of the codebase. Follow the below plan verbatim. Trust the files and references. Do not re-verify what's written in the plan. Explore only when absolutely necessary. First implement all the proposed file changes and then I'll review all the changes together at the end.

## Observations

Your `balance-dashboard` is a mature Electron + React + TypeScript app. The Electron layer is non-trivial: it owns **7 IPC handler groups** (service, config, API, logs, history, COM ports, updater), a `sudoExec` elevation helper (UAC via PowerShell), INI file management at `C:\Windows\SysWOW64\balances.ini`, Windows Event Log polling, and `electron-updater` for auto-updates. The React renderer (`src/`) is clean and fully decoupled from Electron internals — it only touches `window.api.*` via `balanceApi.ts`. The `extraResources` in `electron-builder.json` bundles `install.bat`, `balances.ini`, and `BalanceAgentService.exe`.

---

## Approach

The migration replaces the Electron main process and preload with a **Tauri Rust backend** exposing equivalent `#[tauri::command]` functions. The React frontend is reused almost entirely — only `balanceApi.ts` and `appStore.ts` need adaptation to call Tauri's `invoke()` instead of `window.api.*`. The NSIS installer logic is replaced by Tauri's built-in WiX/NSIS bundler with a `beforeInstallCommands` hook for the Windows service. The `.NET` service and REST API remain completely untouched.

---

## Architecture

```mermaid
graph TD
    subgraph Tauri App
        A[React UI - src/] -->|invoke| B[Tauri Rust Core - src-tauri/]
        B --> C[sc.exe / PowerShell - Service Control]
        B --> D[HTTP fetch - REST API :5001]
        B --> E[File I/O - balances.ini SysWOW64]
        B --> F[PowerShell Get-EventLog - Logs]
        B --> G[serialport crate - COM Ports]
        B --> H[tauri-plugin-updater - Auto Update]
    end
    subgraph Windows System
        C --> I[BalanceAgentService .NET Windows Service]
        D --> I
        E --> I
    end
```

---

## Phase 1 — Preparation

### 1.1 — Audit what is removed vs. reused

| Layer | Electron | Tauri equivalent | Action |
|---|---|---|---|
| `electron/main/index.ts` | App bootstrap, BrowserWindow | `tauri.conf.json` + Rust `main.rs` | **Replace** |
| `electron/preload/index.ts` | `contextBridge` / `ipcRenderer` | Tauri `invoke()` JS API | **Replace** |
| `electron/main/ipc/*.ts` | `ipcMain.handle` handlers | `#[tauri::command]` Rust functions | **Rewrite** |
| `electron/main/utils/exec.ts` | `child_process.execFile` | `std::process::Command` in Rust | **Rewrite** |
| `electron/main/utils/sudoExec.ts` | UAC via PowerShell | Rust `std::process::Command` + `runas` verb | **Rewrite** |
| `electron/main/utils/serviceManager.ts` | `sc.exe` + PowerShell | Rust `std::process::Command` calling `sc.exe` | **Rewrite** |
| `electron/main/utils/iniConfig.ts` | `ini` npm package + fs | `ini` Rust crate + `std::fs` | **Rewrite** |
| `electron/main/utils/historyManager.ts` | `app.getPath('userData')` + JSON | `tauri::api::path::app_data_dir()` + `serde_json` | **Rewrite** |
| `electron/main/utils/comPorts.ts` | `serialport` npm | `serialport` Rust crate | **Rewrite** |
| `electron/main/utils/http.ts` | `fetch` with AbortController | `reqwest` Rust crate (async) | **Rewrite** |
| `electron/main/update.ts` | `electron-updater` | `tauri-plugin-updater` | **Replace** |
| `src/` (all React components, pages, hooks, store) | — | — | **Reuse as-is** |
| `src/renderer/api/balanceApi.ts` | `window.api.*` | `invoke()` from `@tauri-apps/api/core` | **Adapt** |
| `src/shared/ipcChannels.ts` | IPC channel name constants | Tauri command name constants | **Adapt** |
| `src/renderer/store/appStore.ts` | imports `LogEntry` from Electron layer | Move `LogEntry` type to shared | **Minor fix** |
| `electron-builder.json` | NSIS config | `tauri.conf.json` bundler section | **Replace** |
| `vite.config.ts` | `vite-plugin-electron` | `@tauri-apps/vite-plugin` | **Replace** |
| `package.json` deps | `electron`, `electron-builder`, `electron-updater`, `vite-plugin-electron*` | `@tauri-apps/api`, `@tauri-apps/vite-plugin` | **Replace** |

---

## Phase 2 — Project Restructuring

### 2.1 — Target directory layout

```
balance-dashboard/
├── src/                          ← React UI (reused entirely)
│   ├── renderer/
│   │   ├── api/
│   │   │   └── balanceApi.ts     ← adapted to invoke()
│   │   ├── components/
│   │   ├── hooks/
│   │   ├── pages/
│   │   └── store/
│   │       └── appStore.ts       ← LogEntry type moved here
│   ├── shared/
│   │   └── tauriCommands.ts      ← replaces ipcChannels.ts
│   ├── components/
│   ├── App.tsx
│   └── main.tsx
├── src-tauri/                    ← NEW: Tauri Rust backend
│   ├── Cargo.toml
│   ├── build.rs
│   ├── tauri.conf.json
│   ├── icons/
│   └── src/
│       ├── main.rs
│       ├── lib.rs
│       ├── commands/
│       │   ├── mod.rs
│       │   ├── service.rs        ← replaces serviceHandlers.ts + serviceManager.ts
│       │   ├── config.rs         ← replaces configHandlers.ts + iniConfig.ts
│       │   ├── api.rs            ← replaces apiHandlers.ts + http.ts
│       │   ├── logs.rs           ← replaces logHandlers.ts
│       │   ├── history.rs        ← replaces historyHandlers.ts + historyManager.ts
│       │   └── com_ports.rs      ← replaces comPortHandlers.ts + comPorts.ts
│       └── utils/
│           ├── mod.rs
│           ├── exec.rs           ← replaces exec.ts
│           └── sudo_exec.rs      ← replaces sudoExec.ts
├── build/
│   └── installer.nsh             ← kept for NSIS hook (if using NSIS bundler)
├── index.html
├── vite.config.ts                ← updated
├── package.json                  ← updated
├── tailwind.config.js            ← reused
└── tsconfig.json                 ← reused
```

---

## Phase 3 — Rust Backend Implementation

### 3.1 — `Cargo.toml` dependencies

Add these crates to `src-tauri/Cargo.toml`:

| Crate | Purpose |
|---|---|
| `tauri` with features `shell`, `dialog`, `fs`, `path` | Core framework |
| `tauri-plugin-updater` | Auto-update (replaces `electron-updater`) |
| `tauri-plugin-single-instance` | Single instance lock (replaces `app.requestSingleInstanceLock()`) |
| `serde` + `serde_json` | JSON serialization for commands |
| `tokio` | Async runtime |
| `reqwest` with `json` feature | HTTP calls to the REST API (replaces `http.ts`) |
| `ini` | INI file parsing/writing (replaces `ini` npm package) |
| `serialport` | COM port enumeration (replaces `serialport` npm) |
| `windows` or `winapi` | Windows-specific APIs if needed |

### 3.2 — `utils/exec.rs`

Implement an async `exec_file(program, args, timeout_ms)` function using `tokio::process::Command` with `stdout` and `stderr` capture. This replaces `exec.ts`.

### 3.3 — `utils/sudo_exec.rs`

Replicate the `sudoExec` pattern: write a `.ps1` temp file to `%TEMP%`, then call `powershell.exe` with `-Verb RunAs` via `Start-Process`. Use `exec_file` from `exec.rs`. This is the most critical utility — all service control and INI writes depend on it.

### 3.4 — `commands/service.rs`

Expose these Tauri commands, each mapping 1:1 to the existing IPC handlers:

- `get_service_status()` — calls `sc.exe query <name>`, parses `STATE` line
- `start_service()` — calls `sudo_exec` with `sc.exe start`
- `stop_service()` — calls `sudo_exec` with the full stop+kill PowerShell script (port the exact logic from `serviceManager.ts`)
- `restart_service()` — calls `sudo_exec` with the combined restart script
- `install_service()` — resolves the `install.bat` path from Tauri's resource directory and calls `cmd.exe /c`

Use a `Mutex<bool>` (wrapped in `tauri::State`) to replicate the `isOperating` mutex from `serviceManager.ts`.

### 3.5 — `commands/config.rs`

- `read_ini_config()` — reads `C:\Windows\SysWOW64\balances.ini` using the `ini` crate, returns parsed data as `serde_json::Value`
- `write_ini_config(data)` — merges with existing config, serializes with `ini` crate, attempts direct `std::fs::write`, falls back to `sudo_exec` with `Move-Item` from a temp file if `PermissionDenied`

### 3.6 — `commands/api.rs`

- `get_balance_health()` — reads INI for host/port, calls `reqwest::Client` with timeout to `http://{host}:{port}/api/health`
- `get_balance_weight()` — same pattern for `/api/balance/reception`
- `get_network_ips()` — enumerate non-loopback IPv4 addresses using `std::net` or the `local-ip-address` crate

### 3.7 — `commands/logs.rs`

- `get_recent_logs(newest, source)` — runs the PowerShell `Get-EventLog` script via `exec_file`, parses JSON output
- `subscribe_logs(interval_ms, source)` — spawn a `tokio::task` that polls on the interval and emits a Tauri event (`logs:new-entries`) to the frontend window using `app_handle.emit_all()`
- `unsubscribe_logs()` — cancel the background task via a shared `CancellationToken` or `AtomicBool` stored in `tauri::State`

### 3.8 — `commands/history.rs`

- `get_history()` — reads `balance_history.json` from `app_data_dir()`
- `add_history_record(record)` — deduplicates by timestamp+name, prepends, writes back
- `clear_history()` — deletes the file
- `export_history_csv()` — opens a save dialog via `tauri-plugin-dialog`, writes CSV

### 3.9 — `commands/com_ports.rs`

- `list_com_ports()` — uses the `serialport` crate's `available_ports()`, maps to the same `ComPortInfo` shape
- `test_com_port()` — return the same "disabled" stub as the current implementation (architectural compliance)

### 3.10 — `lib.rs` / `main.rs`

Register all commands in `tauri::Builder`:

```
.plugin(tauri_plugin_updater::Builder::new().build())
.plugin(tauri_plugin_single_instance::init(...))
.manage(ServiceLock::default())
.manage(LogSubscription::default())
.invoke_handler(tauri::generate_handler![
    get_service_status, start_service, stop_service, restart_service, install_service,
    read_ini_config, write_ini_config,
    get_balance_health, get_balance_weight, get_network_ips,
    get_recent_logs, subscribe_logs, unsubscribe_logs,
    get_history, add_history_record, clear_history, export_history_csv,
    list_com_ports, test_com_port,
])
```

---

## Phase 4 — Frontend Adaptation

### 4.1 — Replace `vite-plugin-electron` with `@tauri-apps/vite-plugin`

In `vite.config.ts`, remove the `electron()` plugin and replace with `import { defineConfig } from '@tauri-apps/vite-plugin'`. Remove the `dist-electron` output configuration. Keep the `@` alias, Tailwind, and `manualChunks` splitting.

### 4.2 — Update `package.json`

- Remove: `electron`, `electron-builder`, `electron-updater`, `vite-plugin-electron`, `vite-plugin-electron-renderer`
- Add: `@tauri-apps/api`, `@tauri-apps/vite-plugin`, `@tauri-apps/plugin-updater`
- Update scripts: `"dev": "tauri dev"`, `"build": "tauri build"`

### 4.3 — Replace `src/shared/ipcChannels.ts` with `src/shared/tauriCommands.ts`

Define a `COMMANDS` constant object mirroring the same structure but with Tauri command names (snake_case strings matching the Rust function names):

```
service.status  → 'get_service_status'
service.start   → 'start_service'
config.read     → 'read_ini_config'
balance.getHealth → 'get_balance_health'
... etc.
```

### 4.4 — Rewrite `src/renderer/api/balanceApi.ts`

Replace all `window.api.*` calls with `invoke(COMMANDS.xxx, payload)` from `@tauri-apps/api/core`. For event-based APIs (log subscription, updater progress), use `listen('logs:new-entries', handler)` from `@tauri-apps/api/event`.

The shape of every return value must match what the Rust commands return (use `serde` structs on the Rust side that serialize to the same JSON shape the React components already expect).

### 4.5 — Fix `appStore.ts` import

Move the `LogEntry` type definition out of `electron/main/ipc/logHandlers.ts` into `src/shared/types.ts` so `appStore.ts` no longer imports from the Electron layer.

### 4.6 — Remove `src/components/update/` Electron-specific updater UI

Replace with the `@tauri-apps/plugin-updater` equivalent. The `AppUpdater.tsx` component should call `invoke(COMMANDS.updater.check)` and listen to `tauri://update-available` events instead of the Electron IPC updater channels.

### 4.7 — Remove `src/demos/node.ts`

This file uses Node.js APIs directly in the renderer — it is incompatible with Tauri's security model and should be deleted.

---

## Phase 5 — Tauri Configuration

### 5.1 — `tauri.conf.json` key settings

```json
{
  "productName": "Industrial Weighing Dashboard",
  "identifier": "com.balance.industrial-weighing-dashboard",
  "build": {
    "frontendDist": "../dist",
    "devUrl": "http://localhost:5173"
  },
  "app": {
    "windows": [{
      "title": "Industrial Weighing Dashboard",
      "width": 1280,
      "height": 800,
      "resizable": true
    }],
    "security": {
      "csp": "default-src 'self'; connect-src 'self' http://localhost:5001 http://*:5001"
    }
  },
  "bundle": {
    "active": true,
    "targets": ["nsis", "msi"],
    "icon": ["icons/icon.ico", "icons/icon.png"],
    "resources": {
      "../balances.ini": "balances.ini",
      "../install.bat": "install.bat",
      "../BalanceAgentService.exe": "BalanceAgentService.exe"
    },
    "windows": {
      "nsis": {
        "installMode": "perMachine",
        "installerIcon": "icons/icon.ico",
        "sidebarImage": "icons/sidebar.bmp",
        "headerImage": "icons/header.bmp"
      }
    }
  }
}
```

> **CSP note**: The `connect-src` must explicitly allow `http://*:5001` since the REST API is HTTP (not HTTPS) on a local IP. Without this, Tauri's default CSP will block the fetch calls.

### 5.2 — Windows-specific `tauri.conf.json` settings

Set `"requestedExecutionLevel": "requireAdministrator"` under `bundle.windows` to match the current Electron behavior (the app needs admin rights for `sc.exe` and writing to `SysWOW64`).

### 5.3 — NSIS custom script for service installation

Tauri's NSIS bundler supports a `customNsisScript` path. Port the logic from `build/installer.nsh` into a Tauri-compatible NSIS hook that:
1. Copies `BalanceAgentService.exe` and `balances.ini` to their target paths
2. Runs `install.bat` with elevated privileges during installation
3. Stops and removes the service on uninstall

---

## Phase 6 — Packaging & Size Optimization

### 6.1 — Expected size reduction

| | Electron | Tauri |
|---|---|---|
| Installer | ~240 MB | ~3–8 MB |
| Installed | ~850 MB | ~10–20 MB |

### 6.2 — Rust binary size best practices

- In `Cargo.toml` under `[profile.release]`: set `opt-level = "z"` (size-optimized), `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`
- Only enable Tauri features you actually use — avoid enabling `shell-open`, `fs-all`, `http-all` if you only need specific subsets
- Use `cargo bloat` to identify large dependencies before release
- Avoid pulling in `tokio` with all features — use `features = ["rt-multi-thread", "macros", "process", "time"]` only

### 6.3 — Frontend bundle size

- Keep the existing `manualChunks` splitting in `vite.config.ts` (vendor-charts, vendor-icons, vendor)
- Remove `electron-updater` type imports from `balanceApi.ts` — replace with local type definitions
- Remove `src/type/electron-updater.d.ts` after migration

---

## Phase 7 — Auto-Update

Replace `electron-updater` + GitHub releases with `tauri-plugin-updater`. Configure `updater.endpoints` in `tauri.conf.json` pointing to the same GitHub releases repo (`RidaGrimmer/BalanceAgentDashboard`). The update JSON manifest format differs from `electron-updater` — generate it using `tauri build` output and upload alongside the installer artifact.

Update the GitHub Actions workflow at `file:.github/workflows/ci.yml` and `file:balance-dashboard/.github/workflows/build.yml` to:
1. Install Rust toolchain (`dtolnay/rust-toolchain@stable`)
2. Run `tauri build` instead of `electron-builder`
3. Upload the NSIS `.exe` and `latest.json` update manifest as release artifacts

---

## Phase 8 — Migration Risks & Mitigations

| Risk | Severity | Mitigation |
|---|---|---|
| `sudoExec` UAC elevation in Rust | High | Port the exact PowerShell temp-file pattern from `sudoExec.ts`; test with UAC enabled on a real machine |
| INI write to `C:\Windows\SysWOW64\` | High | Rust `std::fs::write` will fail without elevation; implement the same temp-file + `Move-Item` sudo fallback |
| `serialport` Rust crate on Windows | Medium | The crate is well-maintained on Windows; test COM port enumeration early in Phase 3 |
| Tauri CSP blocking HTTP API calls | Medium | Explicitly configure `connect-src` in `tauri.conf.json` to allow `http://*:5001` |
| Log subscription (push events) | Medium | Tauri's `app_handle.emit_all()` replaces `win.webContents.send()` — test the `listen()` subscription in the React layer |
| NSIS custom script compatibility | Medium | Tauri uses NSIS 3.x; test the `installer.nsh` hook in a VM before release |
| `app.getPath('userData')` equivalent | Low | Use `tauri::api::path::app_data_dir(&config)` in Rust — path is identical on Windows |
| `electron-updater` manifest format | Low | Tauri uses a different `latest.json` schema — regenerate from scratch, do not reuse the existing manifest |

---

## Rust Best Practices for This Project

- **Error handling**: Define a custom `AppError` enum implementing `serde::Serialize` so all `#[tauri::command]` functions return `Result<T, AppError>` — this gives the frontend typed error objects instead of raw strings
- **State management**: Use `tauri::State<Mutex<T>>` for shared mutable state (the `isOperating` lock, log subscription handle) — never use global statics
- **Async commands**: Mark all I/O-bound commands as `async` and use `tokio::process::Command` — never block the Tauri event loop with synchronous I/O
- **Structured logging**: Use the `log` crate with `tauri_plugin_log` so Rust-side logs appear in the same log viewer as the Windows Event Log entries
- **Security**: Do not enable `dangerousDisableAssetCspModification` — configure CSP properly in `tauri.conf.json`
- **Windows-only guards**: Wrap all `sc.exe` and PowerShell calls with `#[cfg(target_os = "windows")]` to keep the code compilable on other platforms during development
- **Timeout handling**: Use `tokio::time::timeout()` wrapping every `reqwest` call and every `Command` execution — mirror the `timeoutMs` pattern from the TypeScript utilities