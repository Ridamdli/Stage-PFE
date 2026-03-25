# Industrial Weighing Dashboard

The monitoring and management interface for the Industrial Weighing System, built with **Tauri v2**, **React**, and **TypeScript**.

## 🚀 Development

### Prerequisites

- [Node.js](https://nodejs.org/) (v18 or higher)
- [Rust](https://www.rust-lang.org/) (latest stable)
- [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (standard on Windows 10/11)

### Setup

1. **Install Dependencies**:
   ```bash
   npm install
   ```

2. **Run in Development**:
   ```bash
   npm run tauri dev
   ```

3. **Build for Production**:
   ```bash
   npm run build
   ```
   *Note: This generates a signed Windows installer (`.exe`) in `src-tauri/target/release/bundle/nsis/`.*

---

## 🛠 Features

- **High-Performance UI**: Fast, native-feeling interface powered by Tauri and Vite.
- **Secure Service Control**: Communicates with the background service using elevated PowerShell commands via a Rust bridge.
- **Dynamic Charting**: Real-time weight data visualization using Recharts.
- **Event Polling**: Efficient log streaming from the Windows Event Log.

---

## 📂 Structure

- `src/`: React frontend source code.
  - `renderer/api/`: Typed wrappers for Tauri `invoke()` calls.
  - `renderer/store/`: Zustand state management for global app state.
  - `components/`: Reusable UI components.
- `src-tauri/`: Rust backend and Tauri configuration.
  - `src/commands/`: Rust implementations of exposed system commands.
  - `tauri.conf.json`: Main desktop application configuration.

---

## 🔒 Security

This application utilizes Tauri's security model. Direct Node.js integration is disabled in the renderer. All system-level operations (file I/O, service control) are performed via scoped Rust commands.

---

## 📄 License

MIT License.
