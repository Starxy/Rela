import { useEffect, useState } from 'react'
import { CircleAlert, CircleCheck, CircleMinus, Copy, Download, RefreshCw } from 'lucide-react'
import { api } from '../services/actions'
import { message } from '../services/ipc'
import type { DiagnosticReport } from '../types/protocol'
import { Page, type Run } from './shared'

export function DiagnosticsView({ back, run }: { back: () => void; run: Run }) {
  const [request, setRequest] = useState(0)
  const [report, setReport] = useState<DiagnosticReport>()
  const [error, setError] = useState('')
  const [exported, setExported] = useState<{ at: string; path: string }>()
  const [copying, setCopying] = useState(false)
  const [exporting, setExporting] = useState(false)
  useEffect(() => {
    let live = true
    void api
      .diagnose()
      .then((r) => {
        if (live) setReport(r)
      })
      .catch((e) => {
        if (live) setError(message(e))
      })
    return () => {
      live = false
    }
  }, [request])
  const pending = !report && !error
  const refresh = () => {
    setReport(undefined)
    setError('')
    setExported(undefined)
    setRequest((v) => v + 1)
  }
  const attention = report?.checks.filter((check) => check.level === 'attention').length ?? 0
  return (
    <Page
      title="连接诊断"
      back={back}
      action={
        <button className="icon-btn" aria-label="重新检测" title="重新检测" disabled={pending} onClick={refresh}>
          <RefreshCw size={18} aria-hidden="true" />
        </button>
      }
      footer={report && <>
        {exported?.at === report.generated_at && <p className="export-path" role="status">已保存到 {exported.path}</p>}
        <div className="buttons">
          <button
            className="primary"
            disabled={copying}
            onClick={() => {
              if (copying) return
              setCopying(true)
              void run(() => api.copyReport(report.generated_at), '已复制诊断摘要')
                .finally(() => setCopying(false))
            }}
          >
            <Copy size={15} aria-hidden="true" /> 复制诊断摘要
          </button>
          <button
            className="secondary"
            disabled={exporting}
            onClick={() => {
              if (exporting) return
              setExporting(true)
              void run(async () =>
                setExported({ at: report.generated_at, path: await api.exportReport(report.generated_at) }))
                .finally(() => setExporting(false))
            }}
          >
            <Download size={15} aria-hidden="true" /> 导出诊断文件
          </button>
        </div>
      </>}
    >
      {pending && (
        <>
          <p className="progress-note" role="status">正在检查网络服务、节点与资源…</p>
          <div className="checks-skeleton" aria-hidden="true">
            {[0, 1, 2, 3, 4].map((index) => (
              <div className="skeleton-row" key={index}>
                <span className="skeleton-dot" />
                <div className="skeleton-lines">
                  <span className="skeleton-title" />
                  <span className="skeleton-detail" />
                </div>
              </div>
            ))}
          </div>
        </>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {report && (
        <>
          <div className="report-meta">
            <strong className={attention ? 'attention' : undefined}>
              {attention ? attention + ' 项需关注' : report.checks.length + ' 项检查'}
            </strong>
            <time dateTime={report.generated_at}>{new Date(report.generated_at).toLocaleString('zh-CN')}</time>
          </div>
          <ol className="checks">
            {report.checks.map((c) => {
              const Icon = c.level === 'ok' ? CircleCheck : c.level === 'attention' ? CircleAlert : CircleMinus
              return <li key={c.title} className={c.level === 'ok' ? 'check-ok' : c.level === 'attention' ? 'check-issue' : undefined}>
                <Icon size={18} aria-hidden="true" />
                <div>
                  <div className="check-heading"><strong>{c.title}</strong><span>{c.status}</span></div>
                  <p>{c.detail}</p>
                </div>
              </li>
            })}
          </ol>
        </>
      )}
    </Page>
  )
}
