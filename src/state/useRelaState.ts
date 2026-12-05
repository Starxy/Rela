import { useCallback, useEffect, useState } from 'react'
import { message, snapshot, subscribe } from '../services/ipc'
import type { Snapshot } from '../types/protocol'

export function useRelaState() {
  const [data, setData] = useState<Snapshot>()
  const [error, setError] = useState('')
  const [attempt, setAttempt] = useState(0)
  const retry = useCallback(() => {
    setError('')
    setAttempt((n) => n + 1)
  }, [])
  useEffect(() => {
    let mounted = true
    let unsubscribe: (() => void) | undefined
    const apply = (next: Snapshot) => {
      if (mounted) setData((prev) => (!prev || prev.revision <= next.revision ? next : prev))
    }
    void (async () => {
      const stop = await subscribe(apply)
      if (!mounted) { stop(); return }
      unsubscribe = stop
      apply(await snapshot())
    })().catch((e) => { if (mounted) setError(message(e)) })
    return () => { mounted = false; unsubscribe?.() }
  }, [attempt])
  return { data, error, retry }
}
