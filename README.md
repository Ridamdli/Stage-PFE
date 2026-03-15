# BalanceAgentService

BalanceAgentService is a Windows desktop tool for industrial scale monitoring, configuration, and service management.

## Project Overview

- Tauri desktop application: `balance-dashboard` (React + TypeScript)
- Rust backend commands: `src-tauri/src/commands`
- Windows service: `BalanceAgentService.exe` (control target)
- Simulator (optional): `ScaleSimulator/scale_simulator.py`
- Configuration: `C:\Windows\SysWOW64\balances.ini`

## Main Features

- Windows service lifecycle: install, start, stop, restart, status
- API endpoint health and weight polling (`/api/health`, `/api/balance/reception`)
- COM port detection for serial scales
- Windows Event Log query (Application log, service source)
- INI file management with privilege fallback
- Persistent weight history and CSV export
- Guided setup wizard (first install and configuration)

## Getting Started

### Prerequisites

- Windows 10/11 (x64)
- Node.js 18+
- Rust toolchain + Tauri CLI
- Admin rights for service control and INI writes
- Optional: Python 3 for simulator

### Development

1. `cd balance-dashboard`
2. `npm install`
3. `npm run dev`
4. `npm run tauri dev`

### Build

1. `cd balance-dashboard`
2. `npm run build`
3. `npm run tauri build`
4. Output in `balance-dashboard/src-tauri/target/release/bundle`

## Simulator

1. `cd ScaleSimulator`
2. `pip install -r requirements.txt`
3. `python scale_simulator.py`
4. Configure app API host/port to simulator endpoint (default: `localhost:5001`)

## Configuration

- Config path: `C:\Windows\SysWOW64\balances.ini`
- Use UI config page to edit `api.host`, `api.port`, `balance parameters`
- Save and restart service to apply

## Troubleshooting

- INI write permissions: run app as Administrator and accept UAC.
- Service not available: check service name (`BalanceAgentService` / `BalenceAgentService`).
- Weight API errors: verify the REST target is reachable and correct host/port.

## Commands (Tauri)

- `service_status`, `service_start`, `service_stop`, `service_restart`, `service_install`
- `config_read`, `config_write`
- `com_ports_list`, `com_ports_test`
- `logs_get_recent`, `logs_subscribe`, `logs_unsubscribe`
- `history_get`, `history_add`, `history_clear`, `history_export`
- `network_get_ips`

## Testing

- `npm run test` (Vitest)
- Optional: Playwright smoke tests at `test/smoke.spec.ts`

## Contribution

1. Fork repo
2. Create feature branch
3. PR with summary and test steps

## License

MIT
