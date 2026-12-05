import { useEffect, useRef, useState } from 'react'
import { Check, CircleAlert, CircleCheck, Copy, ExternalLink, Search } from 'lucide-react'
import { api } from '../services/actions'
import type { ProbeResult, Resource, Snapshot } from '../types/protocol'
import { Page, type Run } from './shared'
export const address = (r: Resource) =>
  r.kind === 'ssh'
    ? (r.address.includes(':') ? '[' + r.address + ']' : r.address) + ':' + r.port
    : r.address

function probeLabel(data: Snapshot, result?: ProbeResult) {
  if (!data.resources_ready) {
    return data.connection.stage === 'connected' ? '重新连接当前网络后检测' : '连接后检测端口'
  }
  if (data.probing) return '正在检测端口…'
  if (!result) return '等待端口检测'
  if (result.status === 'reachable') {
    const time = result.elapsed_ms === 0 ? '<1' : result.elapsed_ms
    return `TCP 可达 · ${time} ms`
  }
  return result.status === 'timed_out' ? 'TCP 连接超时' : 'TCP 不可达'
}

export function ResourcesView({ data, back, run }: { data: Snapshot; back: () => void; run: Run }) {
  const [filter, setFilter] = useState('')
  const [probingReq, setProbingReq] = useState(false)
  const [busyIds, setBusyIds] = useState<Record<string, boolean>>({})
  const [copiedId, setCopiedId] = useState<string | null>(null)
  const copyTimer = useRef<ReturnType<typeof setTimeout> | null>(null)
  const mounted = useRef(true)

  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
      if (copyTimer.current !== null) {
        clearTimeout(copyTimer.current)
        copyTimer.current = null
      }
    }
  }, [])

  const items = data.effective.resources
  const connected = data.resources_ready
  const offlineHint = data.connection.stage === 'connected' ? '请重新连接当前网络' : '请先连接网络'
  const searchable = items.length > 6
  const query = searchable ? filter.trim().toLowerCase() : ''
  const visible = query ? items.filter((r) =>
    [r.name, r.description, address(r)].some((s) => s.toLowerCase().includes(query)),
  ) : items

  const reachableCount = items.filter((r) => data.availability[r.id]?.status === 'reachable').length
  const allProbed = connected && !data.probing && items.length > 0 &&
    items.every((r) => data.availability[r.id] !== undefined)
  const probeSummary = !connected || items.length === 0
    ? ''
    : data.probing
      ? '正在检测全部资源端口'
      : allProbed
        ? `端口检测完成，${reachableCount} / ${items.length} 项可达`
        : ''

  const triggerOpen = (r: Resource) => {
    if (busyIds[r.id]) return
    setBusyIds((old) => ({ ...old, [r.id]: true }))
    const isSsh = r.kind === 'ssh'
    void run(
      async () => {
        await api.open(r.id)
        if (isSsh && mounted.current) {
          setCopiedId(r.id)
          if (copyTimer.current !== null) clearTimeout(copyTimer.current)
          copyTimer.current = setTimeout(() => {
            copyTimer.current = null
            setCopiedId(null)
          }, 2000)
        }
      },
      isSsh ? '已复制 ' + r.name + ' 的 SSH 连接说明' : undefined,
    ).finally(() =>
      setBusyIds((old) => {
        const next = { ...old }
        delete next[r.id]
        return next
      }),
    )
  }

  return (
    <Page
      title="实验室资源"
      back={back}
      action={
        <button
          className="text"
          disabled={data.syncing}
          onClick={() => void run(api.sync)}
        >
          同步清单
        </button>
      }
    >
      <div className="resource-tools">
        <small role="status">清单 v{data.manifest_version} · {data.sync_status}</small>
        <span className="sr-only" aria-live="polite">{probeSummary}</span>
        {items.length > 0 && (
          <button
            className="text"
            disabled={!connected || data.probing || probingReq}
            title={!connected ? offlineHint : undefined}
            onClick={() => {
              if (probingReq) return
              setProbingReq(true)
              void run(api.probe).finally(() => setProbingReq(false))
            }}
          >
            重测端口
          </button>
        )}
      </div>
      {searchable && (
        <label className="search">
          <Search size={16} aria-hidden="true" />
          <input
            type="search"
            aria-label="搜索资源"
            placeholder="搜索名称、描述或地址"
            value={filter}
            onChange={(e) => setFilter(e.target.value)}
          />
        </label>
      )}
      {!visible.length && <div className="empty">
        <p>{items.length ? '没有匹配的资源。' : '当前网络暂无实验室资源。'}</p>
        {query && <button className="text" onClick={() => setFilter('')}>清除搜索</button>}
      </div>}
      {visible.map((r) => {
        const status = data.availability[r.id]
        const probed = connected && !data.probing && status !== undefined
        const reachable = probed && status.status === 'reachable'
        const failed = probed && !reachable
        const busy = !!busyIds[r.id]
        const copied = copiedId === r.id
        return (
          <article className="resource" key={r.id}>
            <header>
              <h2>
                {r.kind === 'ssh' ? (
                  <button
                    type="button"
                    className="ssh-resource"
                    disabled={busy}
                    aria-label={'复制 ' + r.name + ' 的 SSH 连接说明'}
                    onClick={() => triggerOpen(r)}
                  >
                    {r.name}
                  </button>
                ) : r.name}
              </h2>
              <span className={'resource-status' + (reachable ? ' reachable' : failed ? ' attention' : '')}>
                {probed && (
                  reachable
                    ? <CircleCheck size={14} aria-hidden="true" />
                    : <CircleAlert size={14} aria-hidden="true" />
                )}
                {probeLabel(data, status)}
              </span>
            </header>
            {r.description && <p>{r.description}</p>}
            <footer>
              <div className="endpoint">
                <span>{r.kind.toUpperCase()}</span> <code>{address(r)}</code>
              </div>
              {r.kind === 'ssh' ? (
                <span className={'ssh-copy-hint' + (copied ? ' copied' : '')} aria-hidden="true">
                  {copied ? (
                    <>
                      <Check size={15} aria-hidden="true" />
                      已复制
                    </>
                  ) : (
                    <>
                      <Copy size={15} aria-hidden="true" />
                      复制连接说明
                    </>
                  )}
                </span>
              ) : (
                <>
                  <button
                    className="icon-btn"
                    aria-label={'复制 ' + r.name + ' 地址'}
                    title="复制地址"
                    onClick={() => void run(() => api.copy(address(r)), '已复制地址')}
                  >
                    <Copy size={15} aria-hidden="true" />
                  </button>
                  <button
                    className="secondary open-resource"
                    disabled={!connected || busy}
                    title={!connected ? offlineHint : undefined}
                    onClick={() => triggerOpen(r)}
                  >
                    打开
                    <ExternalLink size={13} aria-hidden="true" />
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
