import { useState } from 'react'
import type { Release } from '../types/protocol'
import { api } from '../services/actions'
import type { Run } from './shared'
export function UpdateCheck({ run, update = null }: { run: Run; update?: Release | null }) {
  const [checking, setChecking] = useState(false)
  const [checked, setChecked] = useState<Release | null>()
  const release = checked !== undefined ? checked : update
  const check = () => {
    if (checking) return
    setChecking(true)
    setChecked(undefined)
    void run(async () => setChecked(await api.checkUpdate())).finally(() => setChecking(false))
  }
  return (
    <div className="update-check">
      <button className="secondary" onClick={check} disabled={checking}>
        {checking ? '正在检查…' : '检查更新'}
      </button>
      {release && (
        <button className="text" onClick={() => void run(() => api.release(release.version))}>
          下载 {release.version}
        </button>
      )}
      {checked === null && <small role="status">暂无更高版本</small>}
    </div>
  )
}
