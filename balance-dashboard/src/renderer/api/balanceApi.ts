import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export const balanceApi = {
  service: {
    status: (serviceName?: string) => invoke<{ name?: string; state: string }>('service_status', { serviceName }),
    start: (serviceName?: string) => invoke<{ success: boolean; error?: string }>('service_start', { serviceName }),
    stop: (serviceName?: string) => invoke<{ success: boolean; error?: string }>('service_stop', { serviceName }),
    restart: (serviceName?: string) => invoke<{ success: boolean; error?: string }>('service_restart', { serviceName }),
    install: () => invoke<{ success: boolean; error?: string }>('service_install'),
  },
  config: {
    read: (configPath?: string) => invoke<{ path: string; raw: string; data: Record<string, unknown> }>('config_read', { configPath }),
    write: (payload: { path: string; data: Record<string, unknown> }) => invoke<{ success: boolean; error?: string }>('config_write', { data: payload.data }),
  },
  comPorts: {
    list: () => invoke<unknown[]>('com_ports_list'),
    test: (payload: { path: string; baudRate?: number }) => invoke<{ success: boolean; error?: string }>('com_ports_test', { portPath: payload.path, options: { baudRate: payload.baudRate } }),
  },
  network: {
    getIps: () => invoke<string[]>('network_get_ips'),
  },
  balance: {
    getHealth: async () => {
      const cfg = await invoke<{ data: { api?: { host?: string; port?: number } } }>('config_read');
      const host = cfg.data?.api?.host || 'localhost';
      const port = cfg.data?.api?.port || 5001;
      const controller = new AbortController();
      const id = setTimeout(() => controller.abort(), 5000);
      try {
        const res = await fetch(`http://${host}:${port}/api/health`, { signal: controller.signal });
        clearTimeout(id);
        const body = await res.json().catch(() => ({}));
        return { ok: res.ok, body, status: res.status };
      } catch (err) {
        clearTimeout(id);
        return { ok: false, body: { message: err instanceof Error ? err.message : String(err) }, status: 500 };
      }
    },
    getWeight: async () => {
      const cfg = await invoke<{ data: { api?: { host?: string; port?: number } } }>('config_read');
      const host = cfg.data?.api?.host || 'localhost';
      const port = cfg.data?.api?.port || 5001;
      const controller = new AbortController();
      const id = setTimeout(() => controller.abort(), 5000);
      try {
        const res = await fetch(`http://${host}:${port}/api/balance/reception`, { signal: controller.signal });
        clearTimeout(id);
        const body = await res.json().catch(() => ({}));
        return { ok: res.ok, body, status: res.status };
      } catch (err) {
        clearTimeout(id);
        return { ok: false, body: { message: err instanceof Error ? err.message : String(err) }, status: 500 };
      }
    },
  },
  logs: {
    getRecent: (payload?: { newest?: number; source?: string }) => invoke<unknown[]>('logs_get_recent', payload || {}),
    subscribe: (payload?: { intervalMs?: number; source?: string }) => invoke<{ success: boolean }>('logs_subscribe', payload || {}),
    unsubscribe: () => invoke<{ success: boolean }>('logs_unsubscribe'),
    onNewEntries: (listener: (payload: unknown) => void) => {
      let unlistenFn: (() => void) | null = null;
      let isCancelled = false;
      listen<unknown>('logs:new-entries', (event) => {
        if (!isCancelled) listener(event.payload);
      }).then(unlisten => {
        if (isCancelled) unlisten();
        else unlistenFn = unlisten;
      });
      return () => {
        isCancelled = true;
        if (unlistenFn) unlistenFn();
      };
    },
  },
  history: {
    get: () => invoke<unknown[]>('history_get'),
    add: (record: { balanceName: string; weight: number; unit: string; timestamp: string }) => invoke<unknown>('history_add', { record }),
    clear: () => invoke<void>('history_clear'),
    export: () => invoke<boolean>('history_export'),
  },
}
