import { useState } from 'react'
import { CircleCheck, CircleMinus, Copy, ExternalLink, RefreshCw, Search } from 'lucide-react'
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
  const searchable = items.length > 6
  const query = searchable ? filter.trim().toLowerCase() : ''
  const visible = query ? items.filter((r) =>
    [r.name, r.description, address(r)].some((s) => s.toLowerCase().includes(query)),
  ) : items
  return (
    <Page
      title="实验室资源"
      back={back}
      action={
        <button
          className="icon-btn"
          aria-label="刷新状态"
          title="刷新状态"
          disabled={!connected || data.probing}
          onClick={() => void run(api.probe)}
        >
          <RefreshCw />
        </button>
      }
    >
      {searchable && (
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
      {data.probing && <p className="progress-note" role="status">正在检测资源端口…</p>}
      {!visible.length && <div className="empty">
        <p>{items.length ? '没有匹配的资源。' : '当前网络暂无实验室资源。'}</p>
        {query && <button className="text" onClick={() => setFilter('')}>清除搜索</button>}
      </div>}
      {visible.map((r) => {
        const status = data.availability[r.id]
        const probed = connected && typeof status === 'boolean'
        return (
          <article className="resource" key={r.id}>
            <header>
              <h2>
                {r.kind === 'ssh' ? (
                  <button
                    className="ssh-resource"
                    aria-label={'复制 ' + r.name + ' 的 SSH 连接说明'}
                    onClick={() => void run(() => api.open(r.id), '已复制 ' + r.name + ' 的 SSH 连接说明')}
                  >
                    {r.name}
                  </button>
                ) : r.name}
              </h2>
              <span className={'resource-status' + (probed && status ? ' reachable' : '')}>
                {probed && (status ? <CircleCheck size={14} /> : <CircleMinus size={14} />)}
                {!connected ? '连接后检测' : !probed ? '等待检测' : status ? '可访问' : '不可达'}
              </span>
            </header>
            {r.description && <p>{r.description}</p>}
            <footer>
              <div className="endpoint">
                <span>{r.kind.toUpperCase()}</span> <code>{address(r)}</code>
              </div>
              {r.kind === 'ssh' ? (
                <span className="ssh-copy-hint"><Copy size={15} />复制连接说明</span>
              ) : (
                <>
                  <button
                    className="icon-btn"
                    aria-label={'复制 ' + r.name + ' 地址'}
                    title="复制地址"
                    onClick={() => void run(() => api.copy(address(r)), '已复制地址')}
                  >
                    <Copy size={15} />
                  </button>
                  <button
                    className="secondary open-resource"
                    disabled={!connected}
                    title={!connected ? '请先连接网络' : undefined}
                    onClick={() => void run(() => api.open(r.id))}
                  >
                    打开
                    <ExternalLink size={13} />
                  </button>
                </>
              )}
            </footer>
          </article>
        )
      })}
    </Page>
  )
}
