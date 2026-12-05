import { useEffect, useRef, useState } from 'react'
import { UpdateCheck } from './UpdateCheck'
import { ChevronDown } from 'lucide-react'
import { api } from '../services/actions'
import { validCredential } from '../services/credential'
import type { Settings, Snapshot } from '../types/protocol'
import { CredentialField, lines, Page, Switch, type Notify, type Run } from './shared'

function validIpv4(value: string): boolean {
  const parts = value.split('.')
  if (parts.length !== 4) return false
  return parts.every((part) => /^(?:0|[1-9]\d{0,2})$/.test(part) && Number(part) <= 255)
}

function validHttpsUrl(value: string): boolean {
  if (value.length > 2048 || /[\\"\s]/.test(value)) return false
  try {
    const url = new URL(value)
    return url.protocol === 'https:' && !!url.hostname && !url.username && !url.password
  } catch {
    return false
  }
}

function sameList(a: string[], b: string[]): boolean {
  return a.length === b.length && a.every((item, i) => item === b[i])
}

export function SettingsView({
  data,
  back,
  run,
  notify,
}: {
  data: Snapshot
  back: () => void
  run: Run
  notify?: Notify
}) {
  const [draft, setDraft] = useState<Partial<Settings>>({})
  const [networkDraft, setNetworkDraft] = useState<string>()
  const [peersDraft, setPeersDraft] = useState<string>()
  const [gatewayDraft, setGatewayDraft] = useState<string>()
  const [key, setKey] = useState('')
  const [changeKey, setChangeKey] = useState(false)
  const [confirm, setConfirm] = useState<'clear' | 'uninstall'>()
  const [saving, setSaving] = useState(false)
  const [restoring, setRestoring] = useState(false)
  const [fieldError, setFieldError] = useState<{ field: 'gateway' | 'url'; message: string } | null>(null)
  const dialog = useRef<HTMLDialogElement>(null)

  const edit: Settings = {
    ...data.settings,
    ...draft,
  }
  const networkValue =
    networkDraft !== undefined ? networkDraft : (data.settings.network_override ?? data.default_network)
  const peersValue =
    peersDraft !== undefined ? peersDraft : (edit.peers_override?.join('\n') ?? data.default_peers.join('\n'))
  const gatewayValue =
    gatewayDraft !== undefined ? gatewayDraft : (data.settings.gateway_ip ?? data.default_gateway ?? '')

  const online = data.connection.stage === 'connected'
  const disconnected = data.connection.stage === 'idle' || data.connection.stage === 'failed'
  const canSave = !saving && !!edit.device_name.trim() && (!key || (validCredential(key) && disconnected))

  useEffect(() => {
    const element = dialog.current
    if (!confirm || !element) return
    const opener = document.activeElement
    element.showModal()
    return () => {
      element.close()
      if (opener instanceof HTMLElement && opener.isConnected) opener.focus({ preventScroll: true })
    }
  }, [confirm])

  const set = <K extends keyof Settings>(name: K, value: Settings[K]) =>
    setDraft((old) => {
      const next = { ...old, [name]: value }
      if (next[name] === data.settings[name]) delete next[name]
      return next
    })

  const save = (reconnect: boolean) => {
    if (!canSave) return
    const rawGateway = gatewayValue.trim()
    if (rawGateway && !validIpv4(rawGateway)) {
      const msg = '请输入有效的实验室跳板 IPv4 地址。'
      setFieldError({ field: 'gateway', message: msg })
      notify?.(msg, true)
      return
    }
    const gatewayIp = rawGateway && rawGateway !== data.default_gateway ? rawGateway : null
    const customUrl = edit.custom_resources_url?.trim() || null
    if (customUrl && !validHttpsUrl(customUrl)) {
      const msg = '配置源地址必须以 https:// 开头。'
      setFieldError({ field: 'url', message: msg })
      notify?.(msg, true)
      return
    }
    setFieldError(null)

    const net = networkValue.trim()
    const network_override = net && net !== data.default_network ? net : null
    const peers_override =
      peersDraft === undefined
        ? edit.peers_override
        : (() => {
            const parsed = lines(peersDraft)
            return parsed.length > 0 && !sameList(parsed, data.default_peers) ? parsed : null
          })()
    const nextSettings: Settings = {
      ...edit,
      device_name: edit.device_name.trim(),
      network_override,
      peers_override,
      gateway_ip: gatewayIp,
      custom_resources_url: customUrl,
    }
    const nextEffectiveNetwork = nextSettings.network_override ?? data.default_network
    const nextEffectivePeers = nextSettings.peers_override ?? data.default_peers
    const networkChanged =
      nextSettings.device_name !== data.settings.device_name ||
      nextSettings.private_mode !== data.settings.private_mode ||
      nextSettings.disable_p2p !== data.settings.disable_p2p ||
      nextEffectiveNetwork !== data.effective.network ||
      !sameList(nextEffectivePeers, data.effective.peers)

    setSaving(true)
    void run(
      async () => {
        await api.save(nextSettings, key || null)
        setDraft({})
        setNetworkDraft(undefined)
        setPeersDraft(undefined)
        setGatewayDraft(undefined)
        setKey('')
        setChangeKey(false)
        if (reconnect) await api.reconnect()
      },
      online && !reconnect && networkChanged ? '配置已保存，网络变更将在重连后生效。' : '设置已保存',
    ).finally(() => setSaving(false))
  }

  return (
    <Page title="设置" back={back} footer={
      <div className="buttons">
        <button className="primary" disabled={!canSave} onClick={() => save(false)}>
          {saving ? '正在保存…' : '保存'}
        </button>
        {online && <button className="secondary" disabled={!canSave} onClick={() => save(true)}>保存并重连</button>}
      </div>
    }>
      <section className="group">
        <h2>常规与连接</h2>
        <label>
          设备名称
          <input
            maxLength={64}
            value={edit.device_name}
            onChange={(e) => set('device_name', e.target.value)}
          />
        </label>
        <Switch
          name="开机自动启动"
          checked={edit.launch_at_login}
          onChange={(v) => set('launch_at_login', v)}
        />
        <Switch
          name="启动后自动连接"
          checked={edit.auto_connect}
          onChange={(v) => set('auto_connect', v)}
        />
      </section>
      <section className="group">
        <h2>接入与凭据</h2>
        <div className="row">
          <strong>{data.effective.network}</strong>
          <button
            className="text"
            disabled={data.syncing}
            onClick={() => void run(api.sync)}
          >
            立即同步
          </button>
        </div>
        <small>
          {data.sync_status}
          {' · 清单 v' + data.manifest_version}
          {data.synced_at && ' · ' + new Date(data.synced_at).toLocaleString('zh-CN')}
        </small>
        <div className="row">
          <span>凭据{data.has_credential ? '已加密保存' : '未配置'}</span>
          <span className="row-actions">
            <button className="text" aria-expanded={changeKey} onClick={() => {
              if (changeKey) setKey('')
              setChangeKey(!changeKey)
            }}>
              {changeKey ? '取消更换' : '更换凭据'}
            </button>
            <button className="text danger" onClick={() => setConfirm('clear')}>
              清除凭据
            </button>
          </span>
        </div>
        {data.credential_error && <p className="error" role="alert">{data.credential_error.message}</p>}
        {changeKey && <CredentialField value={key} change={setKey} run={run} />}
        {!disconnected && changeKey && (
          <p>
            修改凭据前，请先断开连接。{' '}
            <button className="text" onClick={() => void run(api.disconnect)}>
              断开连接
            </button>
          </p>
        )}
      </section>
      <details className="advanced">
        <summary>
          高级网络设置
          <ChevronDown size={16} aria-hidden="true" />
        </summary>
        <div className="advanced-body">
          <small>普通成员无需修改</small>
          <label>
            网络名称
            <input
              value={networkValue}
              maxLength={128}
              onChange={(e) => {
                const value = e.target.value
                setNetworkDraft(value)
                const target = value.trim() || data.default_network
                if (target !== data.effective.network) setChangeKey(true)
              }}
            />
          </label>
          <label>
            连接节点
            <textarea
              value={peersValue}
              onChange={(e) => setPeersDraft(e.target.value)}
            />
          </label>
          <button
            className="text"
            disabled={restoring}
            onClick={() => {
              if (restoring) return
              setRestoring(true)
              void run(async () => {
                await api.restore()
                setDraft((old) => ({ ...old, peers_override: null }))
                setPeersDraft(undefined)
              }, '已恢复默认线路').finally(() => setRestoring(false))
            }}
          >
            {restoring ? '正在恢复…' : '恢复线上默认节点'}
          </button>
          <label>
            实验室跳板 IPv4
            <input
              value={gatewayValue}
              aria-invalid={fieldError?.field === 'gateway'}
              aria-describedby={fieldError?.field === 'gateway' ? 'gateway-error' : undefined}
              onChange={(e) => {
                if (fieldError?.field === 'gateway') setFieldError(null)
                setGatewayDraft(e.target.value)
              }}
              placeholder={data.default_gateway ? '默认 ' + data.default_gateway : '留空时暂不检测跳板'}
            />
            {fieldError?.field === 'gateway' && (
              <small className="error" id="gateway-error" role="alert">
                {fieldError.message}
              </small>
            )}
          </label>
          <Switch name="私有模式" checked={edit.private_mode} onChange={(v) => set('private_mode', v)} />
          <Switch name="禁用 P2P" checked={edit.disable_p2p} onChange={(v) => set('disable_p2p', v)} />
          <label>
            配置源地址（可选）
            <input
              value={edit.custom_resources_url ?? ''}
              type="url"
              placeholder="https://"
              aria-invalid={fieldError?.field === 'url'}
              aria-describedby={fieldError?.field === 'url' ? 'source-error' : undefined}
              onChange={(e) => {
                if (fieldError?.field === 'url') setFieldError(null)
                set('custom_resources_url', e.target.value || null)
              }}
            />
            {fieldError?.field === 'url' && (
              <small className="error" id="source-error" role="alert">
                {fieldError.message}
              </small>
            )}
          </label>
        </div>
      </details>
      <section className="group">
        <h2>关于与维护</h2>
        <p>
          Rela {data.version} · EasyTier {data.engine_version}
        </p>
        <UpdateCheck run={run} update={data.update} />
        <button className="text danger" onClick={() => setConfirm('uninstall')}>
          卸载本机网络服务
        </button>
      </section>
      {confirm && (
          <dialog ref={dialog} className="confirm" role="alertdialog" aria-modal="true"
            aria-labelledby="confirm-title" aria-describedby="confirm-detail"
            onCancel={(e) => { e.preventDefault(); setConfirm(undefined) }}>
            <h2 id="confirm-title">{confirm === 'clear' ? '清除本机凭据？' : '卸载本机网络服务？'}</h2>
            <p id="confirm-detail">
              {confirm === 'clear'
                ? (disconnected ? '' : '请先断开连接。') + '清除后，需要重新粘贴管理员签发的凭据。'
                : '连接将断开。请在系统授权窗口中确认清理网络引擎与自启项。'}
            </p>
            <div className="buttons">
              <button autoFocus className="secondary" onClick={() => setConfirm(undefined)}>
                取消
              </button>
              {confirm === 'clear' && !disconnected ? (
                <button className="secondary" disabled={data.connection.stage === 'stopping'}
                  onClick={() => void run(api.disconnect)}>断开连接</button>
              ) : <button
                className="primary destructive"
                onClick={() => {
                  const op = confirm
                  setConfirm(undefined)
                  if (op === 'uninstall') {
                    setDraft((old) => {
                      const next = { ...old }
                      delete next.launch_at_login
                      return next
                    })
                  }
                  void run(op === 'clear' ? () => api.save(data.settings, null, true) : api.uninstall)
                }}
              >
                确认{confirm === 'clear' ? '清除' : '卸载'}
              </button>}
            </div>
          </dialog>
      )}
    </Page>
  )
}
