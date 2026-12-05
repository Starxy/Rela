import { useEffect, useRef, useState } from 'react'
import { X } from 'lucide-react'
import { listen } from '@tauri-apps/api/event'
import { useRelaState } from './state/useRelaState'
import { OnboardingView } from './views/OnboardingView'
import { HomeView, phases, type View } from './views/HomeView'
import { ResourcesView } from './views/ResourcesView'
import { SettingsView } from './views/SettingsView'
import { DiagnosticsView } from './views/DiagnosticsView'
import { Page, useActions } from './views/shared'
import { api } from './services/actions'
import logo from '../assets/rela.svg'
export function App() {
  const { data, error, retry } = useRelaState()
  const [view, go] = useState<View>('home')
  const { run, notice, notify, clearNotice } = useActions()
  const returnPage = useRef<string | null>(null)
  const open = (page: View, origin: string = page) => {
    returnPage.current = origin
    go(page)
  }
  const back = () => {
    returnPage.current ??= view
    go('home')
  }
  useEffect(() => {
    if (view === 'home' && returnPage.current) {
      const origin = document.querySelector<HTMLButtonElement>(`[data-page="${returnPage.current}"]`)
      // A new snapshot may have removed the failure-specific diagnostics link.
      const target = origin ?? document.querySelector<HTMLButtonElement>('[data-page="diagnostics"]')
      target?.focus()
      returnPage.current = null
    }
  }, [view])
  useEffect(() => {
    let mounted = true
    const event = listen<'resources' | 'home'>('rela://navigate', (e) => {
      if (!mounted) return
      returnPage.current = e.payload === 'home' ? null : e.payload
      go(e.payload)
    })
    void event.catch(() => {})
    return () => {
      mounted = false
      void event.then((stop) => stop()).catch(() => {})
    }
  }, [])
  useEffect(() => {
    if (!notice) return
    const timer = setTimeout(clearNotice, notice.error ? 6000 : 4000)
    return () => clearTimeout(timer)
  }, [notice, clearNotice])
  let content
  if (!data)
    content = (
      <div className="loading">
        <img src={logo} width="42" alt="Rela" />
        <p role={error ? 'alert' : 'status'} className={error ? 'error' : undefined}>
          {error || '正在读取本机配置…'}
        </p>
        {error && (
          <button type="button" className="secondary" onClick={retry}>
            重试
          </button>
        )}
      </div>
    )
  else if (
    !data.has_credential &&
    (data.connection.stage === 'idle' || data.connection.stage === 'failed')
  )
    content = <OnboardingView data={data} run={run} onSaved={() => {
      returnPage.current = null
      go('home')
    }} />
  else if (view === 'resources') content = <ResourcesView data={data} back={back} run={run} />
  else if (view === 'settings') content = <SettingsView data={data} back={back} run={run} notify={notify} />
  else if (view === 'diagnostics') content = <DiagnosticsView back={back} run={run} />
  else if (view === 'details')
    content = (
      <Page title="连接详情" back={back}>
        <dl className="facts">
          {Object.entries({
            当前状态: data.connection.error?.message || phases[data.connection.stage],
            网络: data.effective.network,
            '虚拟 IP': data.connection.virtual_ip ?? '—',
            探测目标: data.connection.target ?? '—',
            校园网关: data.settings.gateway_ip ?? '未配置',
            接入节点: (data.connection.active_peers.length
              ? data.connection.active_peers
              : data.effective.peers
            ).join('\n'),
            引擎版本: data.engine_version,
          }).map(([k, v]) => (
            <div key={k}>
              <dt>{k}</dt>
              <dd>{v}</dd>
            </div>
          ))}
        </dl>
        {data.connection.virtual_ip && (
          <button
            className="secondary"
            onClick={() => void run(() => api.copy(data.connection.virtual_ip!), '已复制虚拟 IP')}
          >
            复制虚拟 IP
          </button>
        )}
      </Page>
    )
  else content = <HomeView data={data} go={open} run={run} />
  return (
    <main>
      {content}
      {notice && (
        <div key={notice.id} className={'notice' + (notice.error ? ' notice-error' : '')}>
          <span role={notice.error ? 'alert' : 'status'}>{notice.text}</span>
          <button className="icon-btn" aria-label="关闭提示" onClick={clearNotice}>
            <X size={16} aria-hidden="true" />
          </button>
        </div>
      )}
    </main>
  )
}
