import { useState } from 'react'
import {
  Activity,
  ChevronRight,
  Copy,
  FolderOpen,
  Info,
  Power,
  RotateCcw,
  Settings as SettingsIcon,
} from 'lucide-react'
import logo from '../../assets/rela.svg'
import { api } from '../services/actions'
import type { Snapshot, Stage } from '../types/protocol'
import type { Run } from './shared'
import { ConnectionPath } from './ConnectionPath'
export type View = 'home' | 'settings' | 'resources' | 'details' | 'diagnostics'
export const phases: Record<Stage, string> = {
  idle: '点击连接实验室网络',
  deploying: '正在部署网络引擎',
  starting: '正在启动网络服务',
  connecting_peer: '正在连接实验室节点',
  acquiring_ip: '正在分配虚拟 IP',
  waiting_tun: '正在等待虚拟网卡就绪',
  connected: '已连接',
  stopping: '正在停止网络服务',
  failed: '连接失败',
}

const controls = {
  idle: { title: '未连接', button: '连接', label: '连接实验室网络', action: api.connect },
  pending: { title: '正在连接…', button: '取消', label: '取消连接', action: api.disconnect },
  online: { title: '已连接', button: '断开', label: '断开连接', action: api.disconnect },
  stopping: { title: '正在断开…', button: '断开中', label: '正在断开连接', action: api.disconnect },
  failed: { title: '连接失败', button: '重试', label: '重试', action: api.reconnect },
}

function controlMode(stage: Stage) {
  if (stage === 'connected') return 'online'
  if (stage === 'idle' || stage === 'failed' || stage === 'stopping') return stage
  return 'pending'
}

export function HomeView({ data, go, run }: { data: Snapshot; go: (v: View, origin?: string) => void; run: Run }) {
  const [acting, setActing] = useState(false)
  const c = data.connection
  const mode = controlMode(c.stage)
  const on = mode === 'online'
  const control = controls[mode]
  const resources = data.effective.resources
  const available = resources.filter((r) => data.availability[r.id]?.status === 'reachable').length
  const probing = data.resources_ready && data.probing && resources.length > 0
  const measured = data.resources_ready && !data.probing && resources.length > 0 &&
    resources.every((r) => data.availability[r.id] !== undefined)
  return (
    <section className="home">
      <header className="brand-bar">
        <img src={logo} width="28" height="28" alt="" />
        <b>Rela</b>
        <span className="network" title={data.effective.network + (data.settings.peers_override ? ' · 自定义线路' : '')}>
          {data.settings.peers_override && (
            <>
              <span className="custom-route" aria-hidden="true" />
              <span className="sr-only">自定义线路，</span>
            </>
          )}
          {data.effective.network}
        </span>
        <button className="icon-btn" data-page="settings" aria-label="设置" title="设置" onClick={() => go('settings')}>
          <SettingsIcon size={18} aria-hidden="true" />
        </button>
      </header>
      {data.update && (
        <aside className="inline-note release-note" aria-label="版本更新">
          <span>Rela {data.update.version} 已发布</span>
          <button className="text" onClick={() => void run(() => api.release(data.update!.version))}>
            前往下载
          </button>
          <button className="text" onClick={() => void run(() => api.ignore(data.update!.version))}>
            忽略
          </button>
        </aside>
      )}
      <section className={'connection-panel ' + mode} aria-labelledby="connection-title">
        <div className="connection-heading">
          <div className="connection-summary">
            <h1 id="connection-title" aria-live="polite">{control.title}</h1>
            {on && c.virtual_ip ? (
              <button className="copy-ip" title="复制虚拟 IP" aria-label={'复制虚拟 IP ' + c.virtual_ip}
                onClick={() => void run(() => api.copy(c.virtual_ip!), '已复制虚拟 IP')}>
                {c.virtual_ip}<Copy size={14} aria-hidden="true" />
              </button>
            ) : (
              <p role="status">{c.error?.message || phases[c.stage]}</p>
            )}
            {c.stage === 'failed' && (
              <button className="text" data-page="failure-help" onClick={() => go('diagnostics', 'failure-help')}>
                查看诊断
              </button>
            )}
          </div>
          <button
            className="power"
            disabled={c.stage === 'stopping' || acting}
            onClick={() => {
              if (acting) return
              setActing(true)
              void run(control.action).finally(() => setActing(false))
            }}
            aria-label={control.label}
            title={control.label}
          >
            {c.stage === 'failed' ? <RotateCcw size={22} aria-hidden="true" /> : <Power size={22} aria-hidden="true" />}
            <span>{control.button}</span>
          </button>
        </div>
        <ConnectionPath stage={c.stage} />
      </section>
      {on && data.pending_changes && (
        <div className="inline-note">
          {data.has_credential ? (
            <>
              配置已更新，重新连接后生效。
              <button className="text" onClick={() => void run(api.reconnect)}>
                立即重连
              </button>
            </>
          ) : (
            <>
              网络已切换，请断开后配置新凭据。
              <button className="text" onClick={() => void run(api.disconnect)}>
                断开连接
              </button>
            </>
          )}
        </div>
      )}
      <button className={'resource-entry' + (data.resources_ready ? ' ready' : '')}
        data-page="resources" onClick={() => go('resources')}>
        <span className="resource-entry-icon" aria-hidden="true">
          <FolderOpen size={20} />
        </span>
        <span>
          <strong>实验室资源</strong>
          <small>
            {probing
              ? '正在检测端口…'
              : measured
                ? available + ' / ' + resources.length + ' 可访问'
                : '共 ' + resources.length + ' 项'}
          </small>
        </span>
        <ChevronRight size={18} aria-hidden="true" />
      </button>
      <dl className="metrics">
        <div title={c.target ? '实验室跳板 ' + c.target : undefined}>
          <dt>延迟</dt>
          <dd>{c.latency_ms == null ? '—' : c.latency_ms === 0 ? '<1 ms' : c.latency_ms + ' ms'}</dd>
        </div>
        <div>
          <dt>连接方式</dt>
          <dd>{c.method === 'direct' ? '直连' : c.method === 'relay' ? '中继' : '—'}</dd>
        </div>
        <div title={data.effective.gateway ?? undefined}>
          <dt>实验室跳板</dt>
          <dd>
            {!data.effective.gateway
              ? '未配置'
              : c.gateway_online == null
                ? '—'
                : c.gateway_online
                  ? '在线'
                  : '离线'}
          </dd>
        </div>
      </dl>
      <footer className="shortcuts">
        <button data-page="diagnostics" onClick={() => go('diagnostics')}>
          <Activity size={15} aria-hidden="true" />
          连接诊断
        </button>
        <button data-page="details" onClick={() => go('details')}>
          <Info size={15} aria-hidden="true" />
          连接详情
        </button>
      </footer>
    </section>
  )
}
