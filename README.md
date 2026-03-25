# Industrial Weighing System ⚖️

A professional solution for real-time industrial weighing, featuring a robust Windows background service and a modern Tauri-based monitoring dashboard.

## 🚀 Overview

The **Industrial Weighing System** bridges the gap between physical industrial scales and digital systems. It captures precision measurements from serial or RJ45-connected scales and provides a high-performance interface for monitoring, configuration, and diagnostics.

### System Components

| Component | Technology | Description |
|-----------|------------|-------------|
| **BalanceAgentService** | .NET (C#) | Background Windows service that handles serial communication and exposes a local REST API. |
| **Monitoring Dashboard** | Tauri + React | Lightweight desktop application for real-time visualization, configuration, and logs. |

---

## ✨ Key Features

- **Real-time Monitoring**: High-contrast weight gauge and 60-second rolling history chart.
- **Service Management**: Start, Stop, and Restart the Windows service directly from the UI with minimal UAC prompts.
- **Config Editor**: User-friendly interface for managing `balances.ini`.
- **Diagnostics**: Integrated COM port scanner and real-time Windows Event Log streaming.
- **Auto-Updater**: Secure, signed update delivery system.

---

## 🛠️ Tech Stack

- **Backend Service**: .NET (C#) Windows Service.
- **Dashboard Desktop Layer**: Rust (Tauri v2).
- **Dashboard UI Layer**: React, TypeScript, Vite.
- **Styling**: Tailwind CSS, Shadcn UI.
- **State Management**: Zustand.

---

## 🚀 Getting Started

### Prerequisites

- **OS**: Windows 10/11 (Architecture x64).
- **Hardware**: Serial or RJ45-connected industrial scale.
- **Dev Env**: Node.js 18+, Rust (latest stable).

### Installation

1. Clone the repository.
2. The service is managed via the dashboard's **Assistant d'Installation**.
3. For development, see the [Dashboard README](./balance-dashboard/README.md).

---

## 📂 Project Structure

```text
├── BalanceAgentService.exe  # Compiled Windows service binary
├── install.bat              # Service registration script
├── balances.ini             # System configuration file
└── balance-dashboard/       # Tauri Dashboard Source
    ├── src-tauri/           # Rust backend code (Tauri)
    └── src/                 # React frontend code (UI)
```

---

## 📄 License

Copyright © 2026 Industrial Weighing Solutions. All rights reserved.
