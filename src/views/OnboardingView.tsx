import { useState } from 'react'
import { ChevronDown, LockKeyhole } from 'lucide-react'
import logo from '../../assets/rela.svg'
import { api } from '../services/actions'
import { validCredential } from '../services/credential'
import type { Snapshot } from '../types/protocol'
import { CredentialField, lines, type Run } from './shared'

export function OnboardingView({
  data,
  run,
  onSaved,
}: {
  data: Snapshot
  run: Run
  onSaved?: () => void
}) {
  const [key, setKey] = useState('')
  const [device, setDevice] = useState(data.settings.device_name)
  const [network, setNetwork] = useState<string | undefined>()
  const [peers, setPeers] = useState<string | undefined>()
  const [busy, setBusy] = useState(false)
  return (
    <section className="onboarding">
      <header className="welcome">
        <img src={logo} width="56" height="56" alt="Rela" />
        <h1>欢迎使用 Rela</h1>
        <p>
          接入实验室网络 <strong>{network || data.effective.network}</strong>
        </p>
      </header>
      <form
        onSubmit={(e) => {
          e.preventDefault()
          if (busy || !validCredential(key)) return
          setBusy(true)
          void run(async () => {
            await api.onboard(
              key.trim(),
              device.trim(),
              network?.trim() || data.settings.network_override,
              peers === undefined ? data.settings.peers_override : lines(peers),
            )
            setKey('')
            onSaved?.()
          }).finally(() => setBusy(false))
        }}
      >
        {data.credential_error && <p className="error">{data.credential_error.message}</p>}
        <CredentialField value={key} change={setKey} run={run} />
        <details className="advanced">
          <summary>
            自定义设备名称与高级接入
            <ChevronDown size={16} />
          </summary>
          <label>
            设备名称
            <input value={device} maxLength={64} onChange={(e) => setDevice(e.target.value)} />
          </label>
          <label>
            网络名称
            <input
              value={network ?? data.effective.network}
              onChange={(e) => setNetwork(e.target.value)}
            />
          </label>
          <label>
            连接节点
            <textarea
              value={peers ?? data.effective.peers.join('\n')}
              onChange={(e) => setPeers(e.target.value)}
            />
          </label>
        </details>
        <button className="primary" disabled={busy || !validCredential(key) || !device.trim()}>
          保存并立即连接
        </button>
      </form>
      <footer className="privacy">
        <LockKeyhole size={15} />
        <span>
          凭据仅加密保存在本机。
          <br />
          请联系实验室管理员获取。
        </span>
      </footer>
    </section>
  )
}
