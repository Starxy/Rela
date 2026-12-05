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
  const [reloading, setReloading] = useState(false)
  const displayNetwork =
    network === undefined
      ? data.effective.network
      : network.trim() || data.default_network
  return (
    <section className="onboarding">
      <header className="welcome">
        <img src={logo} width="52" height="52" alt="" />
        <div>
          <h1>欢迎使用 Rela</h1>
          <p>接入实验室网络 <strong>{displayNetwork}</strong></p>
        </div>
      </header>
      <form
        onSubmit={(e) => {
          e.preventDefault()
          if (busy || !device.trim() || !validCredential(key)) return
          setBusy(true)
          const nextNetwork =
            network === undefined
              ? data.settings.network_override
              : (() => {
                  const trimmed = network.trim()
                  return trimmed && trimmed !== data.default_network ? trimmed : null
                })()
          const nextPeers =
            peers === undefined
              ? data.settings.peers_override
              : (() => {
                  const parsed = lines(peers)
                  return parsed.length > 0 ? parsed : null
                })()
          void run(async () => {
            await api.onboard(key.trim(), device.trim(), nextNetwork, nextPeers)
            setKey('')
            onSaved?.()
          }).finally(() => setBusy(false))
        }}
      >
        {data.credential_error && (
          <div className="credential-alert" role="alert">
            <p className="error">{data.credential_error.message}</p>
            <button
              type="button"
              className="text"
              disabled={reloading}
              onClick={() => {
                if (reloading) return
                setReloading(true)
                void run(api.reloadCredential).finally(() => setReloading(false))
              }}
            >
              {reloading ? '正在重试…' : '重试读取凭据'}
            </button>
          </div>
        )}
        <CredentialField value={key} change={setKey} run={run} />
        <button className="primary connect-submit" disabled={busy || !validCredential(key) || !device.trim()}>
          {busy ? '正在保存…' : '保存并立即连接'} <ArrowRight size={16} aria-hidden="true" />
        </button>
        <details className="advanced">
          <summary>
            自定义设备名称与高级接入
            <ChevronDown size={16} aria-hidden="true" />
          </summary>
          <div className="advanced-body">
            <label>
              设备名称
              <input value={device} maxLength={64} onChange={(e) => setDevice(e.target.value)} />
            </label>
            <label>
              网络名称
              <input
                value={network ?? data.effective.network}
                maxLength={128}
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
          </div>
        </details>
      </form>
      <footer className="privacy">
        <LockKeyhole size={15} aria-hidden="true" />
        <span>凭据由实验室管理员签发，仅加密保存在本机。</span>
      </footer>
    </section>
  )
}
