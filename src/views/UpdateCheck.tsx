import { useState } from 'react'
import type { Release } from '../types/protocol'
import { api } from '../services/actions'
import type { Run } from './shared'
export function UpdateCheck({ run }: { run: Run }) {
  const [checking, setChecking] = useState(false)
  const [release, setRelease] = useState<Release | null>()
  const check = () => {
    setChecking(true)
    setRelease(undefined)
    void run(async () => setRelease(await api.checkUpdate())).finally(() => setChecking(false))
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
      {release === null && <small role="status">暂无更高版本</small>}
    </div>
  )
}
