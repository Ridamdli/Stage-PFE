export type LogEntry = {
  time: string
  level: 'Information' | 'Warning' | 'Error' | 'Unknown'
  source?: string
  message: string
}

export type ServiceState = 'running' | 'stopped' | 'unknown'

export type ServiceStatus = {
  name?: string
  state: ServiceState
}

export type ServiceResult = {
  success: boolean
  error?: string
  name?: string
}

export type IniReadResult = {
  path: string
  raw: string
  data: Record<string, unknown>
}

export type WriteResult = {
  success: boolean
  error?: string
}

export type ApiResponse = {
  ok: boolean
  status: number
  body: unknown
}

export type ComPortInfo = {
  path: string
  manufacturer?: string
  serial_number?: string
  product_id?: string
  vendor_id?: string
}

export type ComPortTestResult = {
  success: boolean
  error?: string
}

export type BalanceRecord = {
  id: string
  balanceName: string
  weight: number
  unit: string
  timestamp: string
}
