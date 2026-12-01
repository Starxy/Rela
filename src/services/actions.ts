import { invoke } from '@tauri-apps/api/core'
import type { DiagnosticReport, Release, Settings, Snapshot } from '../types/protocol'
export const api = {
  diagnose: () => invoke<DiagnosticReport>('run_diagnostics'),
  copyReport: (generatedAt: string) => invoke<void>('copy_diagnostics', { generatedAt }),
  exportReport: (generatedAt: string) => invoke<string>('export_diagnostics', { generatedAt }),
  checkUpdate: () => invoke<Release | null>('check_update'),
  ignore: (version: string) => invoke<void>('ignore_update', { version }),
  release: (version: string) => invoke<void>('open_release_page', { version }),
  connect: () => invoke<void>('connect'),
  disconnect: () => invoke<void>('disconnect'),
  reconnect: () => invoke<void>('reconnect'),
  onboard: (
    credential: string,
    deviceName: string,
    networkOverride: string | null,
    peersOverride: string[] | null,
  ) => invoke<void>('complete_onboarding', { credential, deviceName, networkOverride, peersOverride }),
  save: (settings: Settings, credential: string | null = null, clear = false) =>
    invoke<void>('save_settings', { update: { settings, credential, clear } }),
  restore: () => invoke<void>('restore_default_peers'),
  sync: () => invoke<void>('sync_remote_config'),
  probe: () => invoke<void>('probe_resources'),
  open: (id: string) => invoke<void>('open_resource', { id }),
  paste: () => invoke<string>('paste_credential'),
  copy: (text: string) => invoke<void>('copy_text', { text }),
  uninstall: () => invoke<void>('uninstall_service'),
  getSettings: () => invoke<Snapshot>('get_settings'),
}
