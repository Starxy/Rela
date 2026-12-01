export interface Settings {
  schema_version: number
  device_name: string
  launch_at_login: boolean
  auto_connect: boolean
  network_override: string | null
  peers_override: string[] | null
  private_mode: boolean
  disable_p2p: boolean
  gateway_ip: string | null
  custom_resources_url: string | null
  ignored_release_version: string | null
}
export interface Resource {
  id: string
  name: string
  kind: 'web' | 'nas' | 'ssh'
  address: string
  port: number | null
  description: string
}
export interface Snapshot {
  update: Release | null
  connection: Connection
  availability: Record<string, boolean>
  probing: boolean
  resources_ready: boolean
  pending_changes: boolean
  version: string
  engine_version: string
  revision: number
  settings: Settings
  effective: { network: string; peers: string[]; resources: Resource[] }
  default_network: string
  default_peers: string[]
  has_credential: boolean
  credential_error: { code: string; message: string } | null
  synced_at: string | null
  manifest_version: number | null
  sync_status: string
}
export type Stage =
  | 'idle'
  | 'deploying'
  | 'starting'
  | 'connecting_peer'
  | 'acquiring_ip'
  | 'waiting_tun'
  | 'connected'
  | 'stopping'
  | 'failed'
export interface Connection {
  stage: Stage
  virtual_ip: string | null
  target: string | null
  latency_ms: number | null
  method: 'direct' | 'relay' | null
  gateway_online: boolean | null
  error: { code: string; message: string } | null
  active_peers: string[]
}
export interface Release {
  version: string
  tag: string
}
export interface DiagnosticReport {
  generated_at: string
  version: string
  checks: { title: string; status: string; detail: string }[]
}
