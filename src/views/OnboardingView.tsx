import { useState } from 'react'
import { ArrowRight, ChevronDown, LockKeyhole } from 'lucide-react'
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
        <img src={logo} width="70" height="70" alt="" />
        <div>
          <h1>欢迎使用 Rela</h1>
          <p>接入实验室网络 <strong>{network || data.effective.network}</strong></p>
        </div>
      </header>
      <form
        onSubmit={(e) => {
          e.preventDefault()
          if (busy || !device.trim() || !validCredential(key)) return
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
        {data.credential_error && <p className="error" role="alert">{data.credential_error.message}</p>}
        <CredentialField value={key} change={setKey} run={run} />
        <button className="primary connect-submit" disabled={busy || !validCredential(key) || !device.trim()}>
          {busy ? '正在保存…' : '保存并立即连接'} <ArrowRight size={17} />
        </button>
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
      </form>
      <footer className="privacy">
        <LockKeyhole size={15} />
        <span>凭据由实验室管理员签发，仅加密保存在本机。</span>
      </footer>
    </section>
  )
}
