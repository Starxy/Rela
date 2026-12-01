import { useState } from 'react'
import { UpdateCheck } from './UpdateCheck'
import { ChevronDown } from 'lucide-react'
import { api } from '../services/actions'
import { validCredential } from '../services/credential'
import type { Settings, Snapshot } from '../types/protocol'
import { CredentialField, lines, Page, Switch, type Run } from './shared'

export function SettingsView({ data, back, run }: { data: Snapshot; back: () => void; run: Run }) {
  const [edit, setEdit] = useState<Settings>({ ...data.settings })
  const [key, setKey] = useState('')
  const [changeKey, setChangeKey] = useState(false)
  const [confirm, setConfirm] = useState<'clear' | 'uninstall'>()
  const [saving, setSaving] = useState(false)
  const online = data.connection.stage === 'connected'
  const disconnected = data.connection.stage === 'idle' || data.connection.stage === 'failed'
  const set = <K extends keyof Settings>(name: K, value: Settings[K]) =>
    setEdit((old) => ({ ...old, [name]: value }))
  const save = (reconnect: boolean) => {
    setSaving(true)
    void run(
      async () => {
        await api.save(
          {
            ...edit,
            device_name: edit.device_name.trim(),
            network_override: edit.network_override?.trim() || null,
            peers_override: edit.peers_override?.map((s) => s.trim()).filter(Boolean).length
              ? lines(edit.peers_override.join('\n'))
              : null,
          },
          key || null,
        )
        setKey('')
        setChangeKey(false)
        if (reconnect) await api.reconnect()
      },
      online && !reconnect ? '配置已保存，网络变更将在重连后生效。' : '设置已保存',
    ).finally(() => setSaving(false))
  }
  return (
    <Page title="设置" back={back}>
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
            disabled={data.sync_status === '同步中'}
            onClick={() => void run(api.sync)}
          >
            立即同步
          </button>
        </div>
        <small>
          {data.sync_status}
          {data.manifest_version !== null && ' · 清单 v' + data.manifest_version}
          {data.synced_at && ' · ' + new Date(data.synced_at).toLocaleString('zh-CN')}
        </small>
        <div className="row">
          <span>凭据{data.has_credential ? '已加密保存' : '未配置'}</span>
          <button className="text" onClick={() => setChangeKey(!changeKey)}>
            更换凭据
          </button>
          <button className="text danger" onClick={() => setConfirm('clear')}>
            清除凭据
          </button>
        </div>
        {changeKey && <CredentialField value={key} change={setKey} run={run} />}
        {!disconnected && (changeKey || confirm === 'clear') && (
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
          <ChevronDown size={16} />
        </summary>
        <small>普通成员无需修改</small>
        <label>
          网络名称
          <input
            value={edit.network_override ?? data.default_network}
            onChange={(e) => {
              set('network_override', e.target.value || null)
              setChangeKey(true)
            }}
          />
        </label>
        <label>
          连接节点
          <textarea
            value={edit.peers_override?.join('\n') ?? data.default_peers.join('\n')}
            onChange={(e) => set('peers_override', e.target.value.split('\n'))}
          />
        </label>
        <button
          className="text"
          onClick={() =>
            void run(async () => {
              await api.restore()
              setEdit((s) => ({ ...s, network_override: null, peers_override: null }))
            }, '已恢复默认线路')
          }
        >
          恢复线上默认节点
        </button>
        <label>
          校园网关 IPv4（可选）
          <input
            value={edit.gateway_ip ?? ''}
            onChange={(e) => set('gateway_ip', e.target.value || null)}
            placeholder="留空时检测远端节点"
          />
        </label>
        <Switch name="私有模式" checked={edit.private_mode} onChange={(v) => set('private_mode', v)} />
        <Switch name="禁用 P2P" checked={edit.disable_p2p} onChange={(v) => set('disable_p2p', v)} />
        <label>
          配置源地址（可选）
          <input
            value={edit.custom_resources_url ?? ''}
            type="url"
            placeholder="https://"
            onChange={(e) => set('custom_resources_url', e.target.value || null)}
          />
        </label>
      </details>
      <div className="buttons">
        <button
          className="primary"
          disabled={saving || !edit.device_name.trim() || (!!key && !validCredential(key))}
          onClick={() => save(false)}
        >
          保存
        </button>
        {online && (
          <button className="secondary" disabled={saving} onClick={() => save(true)}>
            保存并重连
          </button>
        )}
      </div>
      <section className="group">
        <h2>关于与维护</h2>
        <p>
          Rela {data.version} · EasyTier {data.engine_version}
        </p>
        <UpdateCheck run={run} />
        <button className="text danger" onClick={() => setConfirm('uninstall')}>
          卸载本机网络服务
        </button>
      </section>
      {confirm && (
        <div className="scrim">
          <section className="confirm" role="alertdialog" aria-modal="true" aria-label="确认操作">
            <h2>{confirm === 'clear' ? '清除本机凭据？' : '卸载本机网络服务？'}</h2>
            <p>
              {confirm === 'clear'
                ? '清除后，需要重新粘贴管理员签发的凭据。'
                : '连接将断开。请在系统授权窗口中确认清理网络引擎与自启项。'}
            </p>
            <div className="buttons">
              <button autoFocus className="secondary" onClick={() => setConfirm(undefined)}>
                取消
              </button>
              <button
                className="primary"
                disabled={confirm === 'clear' && !disconnected}
                onClick={() => {
                  const op = confirm
                  setConfirm(undefined)
                  void run(op === 'clear' ? () => api.save(data.settings, null, true) : api.uninstall)
                }}
              >
                确认{confirm === 'clear' ? '清除' : '卸载'}
              </button>
            </div>
          </section>
        </div>
      )}
    </Page>
  )
}
