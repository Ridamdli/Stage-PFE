export const COMMANDS = {
  service: {
    status: 'get_service_status',
    start: 'start_service',
    stop: 'stop_service',
    restart: 'restart_service',
    install: 'install_service',
  },
  config: {
    read: 'read_ini_config',
    write: 'write_ini_config',
  },
  comPorts: {
    list: 'list_com_ports',
    test: 'test_com_port',
  },
  balance: {
    getWeight: 'get_balance_weight',
    getHealth: 'get_balance_health',
  },
  network: {
    getIps: 'get_network_ips',
    testConnection: 'test_api_connection',
  },
  logs: {
    subscribe: 'subscribe_logs',
    unsubscribe: 'unsubscribe_logs',
    getRecent: 'get_recent_logs',
    newEntries: 'logs:new-entries', // Event name, not a command
  },
  history: {
    get: 'get_history',
    add: 'add_history_record',
    clear: 'clear_history',
    export: 'export_history_csv',
  },
} as const
