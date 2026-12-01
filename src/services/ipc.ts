import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import type { Snapshot } from '../types/protocol'
export const snapshot = () => invoke<Snapshot>('get_app_snapshot')
export const subscribe = (receive: (s: Snapshot) => void) =>
  listen<Snapshot>('rela://state-changed', event => receive(event.payload))
export function message(error: unknown): string {
  if (typeof error === 'object' && error && 'code' in error && 'message' in error && typeof error.message === 'string') return error.message
  return '无法完成此操作，请重试。'
}
