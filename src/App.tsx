import { useEffect, useState } from 'react'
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
  const { data, error } = useRelaState()
  const [view, go] = useState<View>('home')
  const { run, notice, setNotice } = useActions()
  const back = () => go('home')
  useEffect(() => {
    let mounted = true
    const event = listen<'resources' | 'home'>('rela://navigate', (e) => {
      if (mounted) go(e.payload)
    })
    return () => {
      mounted = false
      void event.then((stop) => stop())
    }
  }, [])
  useEffect(() => {
    if (!notice) return
    const timer = setTimeout(() => setNotice(''), 4000)
    return () => clearTimeout(timer)
  }, [notice, setNotice])
  let content
  if (!data)
    content = (
      <div className="loading">
        <img src={logo} width="42" alt="Rela" />
        <p>{error || '正在读取本机配置…'}</p>
      </div>
    )
  else if (!data.has_credential && data.connection.stage !== 'connected')
    content = <OnboardingView data={data} run={run} onSaved={back} />
  else if (view === 'resources') content = <ResourcesView data={data} back={back} run={run} />
  else if (view === 'settings') content = <SettingsView data={data} back={back} run={run} />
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
  else content = <HomeView data={data} go={go} run={run} />
  return (
    <main>
      {content}
      {notice && (
        <button className="notice" role="status" onClick={() => setNotice('')}>
          {notice}
        </button>
      )}
    </main>
  )
}
