import { useState } from 'react'
import { Copy, ExternalLink, RefreshCw, Search } from 'lucide-react'
import { api } from '../services/actions'
import type { Resource, Snapshot } from '../types/protocol'
import { Page, type Run } from './shared'
export const address = (r: Resource) =>
  r.kind === 'ssh'
    ? (r.address.includes(':') ? '[' + r.address + ']' : r.address) + ':' + r.port
    : r.address
export function ResourcesView({ data, back, run }: { data: Snapshot; back: () => void; run: Run }) {
  const [filter, setFilter] = useState('')
  const items = data.effective.resources
  const connected = data.resources_ready
  const visible = items.filter((r) =>
    [r.name, r.description, r.address].some((s) => s.toLowerCase().includes(filter.toLowerCase())),
  )
  return (
    <Page
      title="实验室资源"
      back={back}
      action={
        <button
          className="icon-btn"
          aria-label="刷新状态"
          disabled={!connected || data.probing}
          onClick={() => void run(api.probe)}
        >
          <RefreshCw />
        </button>
      }
    >
      {items.length > 6 && (
        <label className="search">
          <Search size={16} />
          <input
            type="search"
            aria-label="搜索资源"
            placeholder="搜索名称、描述或地址"
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
          />
        </label>
      )}
      {!visible.length && (
        <p className="empty">{items.length ? '没有匹配的资源。' : '当前网络暂无实验室资源。'}</p>
      )}
      {visible.map((r) => {
        const status = data.availability[r.id]
        return (
          <article className="resource" key={r.id}>
            <header>
              <h2>{r.name}</h2>
              <span className="badge">{r.kind.toUpperCase()}</span>
            </header>
            {r.description && <p>{r.description}</p>}
            <code>{address(r)}</code>
            <footer>
              <small className={status && connected ? 'reachable' : ''}>
                {!connected
                  ? '连接后检测'
                  : status === undefined
                    ? '等待检测'
                    : status
                      ? '可访问'
                      : '不可达'}
              </small>
              <button
                className="icon-btn"
                aria-label={'复制 ' + r.name + ' 地址'}
                onClick={() => void run(() => api.copy(address(r)), '已复制地址')}
              >
                <Copy size={15} />
              </button>
              <button
                className="secondary"
                disabled={!connected}
                title={!connected ? '请先连接网络' : undefined}
                onClick={() => void run(() => api.open(r.id))}
              >
                打开
                <ExternalLink size={13} />
              </button>
            </footer>
          </article>
        )
      })}
    </Page>
  )
}
