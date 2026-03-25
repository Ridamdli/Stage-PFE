// Typed wrappers around Tauri invoke() calls.
// This file replaces the Electron window.api.* calls with Tauri's invoke().

import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { COMMANDS } from '@/shared/tauriCommands'
import type {
  ServiceStatus,
  ServiceResult,
  IniReadResult,
  WriteResult,
  ApiResponse,
  ComPortInfo,
  ComPortTestResult,
  LogEntry,
  BalanceRecord,
} from '@/shared/types'

export const balanceApi = {
  service: {
    status: () => invoke<ServiceStatus>(COMMANDS.service.status),
    start: () => invoke<ServiceResult>(COMMANDS.service.start),
    stop: () => invoke<ServiceResult>(COMMANDS.service.stop),
    restart: () => invoke<ServiceResult>(COMMANDS.service.restart),
    install: () => invoke<ServiceResult>(COMMANDS.service.install),
  },
  config: {
    read: () => invoke<IniReadResult>(COMMANDS.config.read),
    write: (payload: { data: Record<string, unknown> }) =>
      invoke<WriteResult>(COMMANDS.config.write, { data: payload.data }),
  },
  comPorts: {
    list: () => invoke<ComPortInfo[]>(COMMANDS.comPorts.list),
    test: (payload: { path: string; baudRate?: number }) =>
      invoke<ComPortTestResult>(COMMANDS.comPorts.test, {
        path: payload.path,
        baudRate: payload.baudRate,
      }),
  },
  network: {
    getIps: () => invoke<string[]>(COMMANDS.network.getIps),
    testConnection: (host: string, port: number) => invoke<boolean>(COMMANDS.network.testConnection, { host, port }),
  },
  balance: {
    getHealth: () => invoke<ApiResponse>(COMMANDS.balance.getHealth),
    getWeight: () => invoke<ApiResponse>(COMMANDS.balance.getWeight),
  },
  logs: {
    getRecent: (payload?: { newest?: number; source?: string }) =>
      invoke<LogEntry[]>(COMMANDS.logs.getRecent, {
        newest: payload?.newest,
        source: payload?.source,
      }),
    subscribe: (payload?: { intervalMs?: number; source?: string }) =>
      invoke<{ success: boolean; error?: string }>(COMMANDS.logs.subscribe, {
        intervalMs: payload?.intervalMs,
        source: payload?.source,
      }),
    unsubscribe: () =>
      invoke<{ success: boolean; error?: string }>(COMMANDS.logs.unsubscribe),
    onNewEntries: (listener: (payload: LogEntry[]) => void): UnlistenFn | (() => void) => {
      let unlisten: UnlistenFn | null = null
      listen<LogEntry[]>(COMMANDS.logs.newEntries, (event) => {
        listener(event.payload)
      }).then((fn) => {
        unlisten = fn
      })
      // Return a synchronous cleanup function
      return () => {
        if (unlisten) unlisten()
      }
    },
  },
  updater: {
    // Updater is handled separately via @tauri-apps/plugin-updater
    // These stubs maintain API compatibility for any existing callers
    check: async () => ({ message: 'Use @tauri-apps/plugin-updater directly' }),
    startDownload: async () => {},
    quitAndInstall: async () => {},
    // eslint-disable-next-line @typescript-eslint/no-unused-vars
    onCanAvailable: (_listener: (payload: { update: boolean; version: string; newVersion?: string }) => void) => () => {},
    // eslint-disable-next-line @typescript-eslint/no-unused-vars
    onError: (_listener: (payload: { message?: string; error?: Error }) => void) => () => {},
    // eslint-disable-next-line @typescript-eslint/no-unused-vars
    onDownloadProgress: (_listener: (payload: unknown) => void) => () => {},
    // eslint-disable-next-line @typescript-eslint/no-unused-vars
    onDownloaded: (_listener: () => void) => () => {},
  },
  history: {
    get: () => invoke<BalanceRecord[]>(COMMANDS.history.get),
    add: (record: { balanceName: string; weight: number; unit: string; timestamp: string }) =>
      invoke<BalanceRecord | null>(COMMANDS.history.add, { record }),
    clear: () => invoke<void>(COMMANDS.history.clear),
    export: () => invoke<boolean>(COMMANDS.history.export),
  },
}
