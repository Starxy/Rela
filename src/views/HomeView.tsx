import {
  Activity,
  ChevronRight,
  Copy,
  FolderOpen,
  Info,
  Power,
  Settings as SettingsIcon,
} from 'lucide-react'
import logo from '../../assets/rela.svg'
import { api } from '../services/actions'
import type { Snapshot, Stage } from '../types/protocol'
import type { Run } from './shared'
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
export function HomeView({ data, go, run }: { data: Snapshot; go: (v: View) => void; run: Run }) {
  const c = data.connection
  const on = c.stage === 'connected'
  const pending = !['idle', 'connected', 'failed', 'stopping'].includes(c.stage)
  const title = on
    ? '已连接'
    : pending
      ? '正在连接…'
      : c.stage === 'failed'
        ? '连接失败'
        : c.stage === 'stopping'
          ? '正在断开…'
          : '未连接'
  const action = on || pending ? api.disconnect : c.stage === 'failed' ? api.reconnect : api.connect
  const available = Object.values(data.availability).filter(Boolean).length
  const count = data.effective.resources.length
  return (
    <section className="home">
      <header className="brand-bar">
        <img src={logo} width="31" height="31" alt="" />
        <b>Rela</b>
        <span className="network" title={data.settings.peers_override ? '自定义线路' : undefined}>
          {data.settings.peers_override && '• '}
          {data.effective.network}
        </span>
        <button className="icon-btn" aria-label="设置" onClick={() => go('settings')}>
          <SettingsIcon />
        </button>
      </header>
      {data.update && (
        <aside className="inline-note release-note">
          <span>Rela {data.update.version} 已发布</span>
          <button className="text" onClick={() => void run(() => api.release(data.update!.version))}>
            前往下载
          </button>
          <button className="text" onClick={() => void run(() => api.ignore(data.update!.version))}>
            忽略
          </button>
        </aside>
      )}
      <div className={'control ' + (on ? 'online' : pending ? 'pending' : c.stage)}>
        <button
          className="power"
          disabled={c.stage === 'stopping'}
          onClick={() => void run(action)}
          aria-label={
            pending ? '取消连接' : on ? '断开连接' : c.stage === 'failed' ? '重试' : '连接实验室网络'
          }
        >
          <Power size={39} strokeWidth={1.55} />
        </button>
        <h1>{title}</h1>
        {on && c.virtual_ip ? (
          <button
            className="copy-ip"
            onClick={() => void run(() => api.copy(c.virtual_ip!), '已复制虚拟 IP')}
          >
            {c.virtual_ip}
            <Copy size={13} />
          </button>
        ) : (
          <p role="status">
            {c.error?.message || phases[c.stage]}
            {pending && <small>再次点击可取消</small>}
          </p>
        )}
        {c.stage === 'failed' && (
          <button className="text" onClick={() => go('diagnostics')}>
            查看诊断
          </button>
        )}
      </div>
      {on && data.pending_changes && (
        <div className="inline-note">
          配置已更新，重新连接后生效。
          <button className="text" onClick={() => void run(api.reconnect)}>
            立即重连
          </button>
        </div>
      )}
      <dl className="metrics">
        <div title={c.target ?? undefined}>
          <dt>延迟</dt>
          <dd>{c.latency_ms == null ? '—' : c.latency_ms + ' ms'}</dd>
        </div>
        <div>
          <dt>连接方式</dt>
          <dd>{c.method === 'direct' ? '直连' : c.method === 'relay' ? '中继' : '—'}</dd>
        </div>
        <div>
          <dt>校园网关</dt>
          <dd>
            {!data.settings.gateway_ip
              ? '未配置'
              : c.gateway_online == null
                ? '—'
                : c.gateway_online
                  ? '在线'
                  : '离线'}
          </dd>
        </div>
      </dl>
      <button className="resource-entry" onClick={() => go('resources')}>
        <FolderOpen />
        <span>
          <strong>实验室资源</strong>
          <small>
            {on && Object.keys(data.availability).length === count
              ? available + ' / ' + count + ' 可访问'
              : '共 ' + count + ' 项'}
          </small>
        </span>
        <ChevronRight size={17} />
      </button>
      <footer className="shortcuts">
        <button onClick={() => go('diagnostics')}>
          <Activity size={16} />
          连接诊断
        </button>
        <button onClick={() => go('details')}>
          <Info size={16} />
          连接详情
        </button>
      </footer>
    </section>
  )
}
