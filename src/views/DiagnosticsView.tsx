import { useEffect, useState } from 'react'
import { Copy, Download, RefreshCw } from 'lucide-react'
import { api } from '../services/actions'
import { message } from '../services/ipc'
import type { DiagnosticReport } from '../types/protocol'
import { Page, type Run } from './shared'

export function DiagnosticsView({ back, run }: { back: () => void; run: Run }) {
  const [request, setRequest] = useState(0)
  const [report, setReport] = useState<DiagnosticReport>()
  const [error, setError] = useState('')
  const [path, setPath] = useState('')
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
    setPath('')
    setRequest((v) => v + 1)
  }
  return (
    <Page
      title="连接诊断"
      back={back}
      action={
        <button className="icon-btn" aria-label="重新检测" disabled={pending} onClick={refresh}>
          <RefreshCw />
        </button>
      }
    >
      {pending && <p role="status">正在检查网络服务、节点与资源…</p>}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {report && (
        <>
          <small>{new Date(report.generated_at).toLocaleString('zh-CN')}</small>
          <ol className="checks">
            {report.checks.map((c) => (
              <li key={c.title}>
                <div className="row">
                  <strong>{c.title}</strong>
                  <span className={'badge ' + (c.status === '正常' ? 'reachable' : '')}>{c.status}</span>
                </div>
                <p>{c.detail}</p>
              </li>
            ))}
          </ol>
          <div className="buttons">
            <button
              className="secondary"
              onClick={() => void run(() => api.copyReport(report.generated_at), '已复制诊断摘要')}
            >
              <Copy size={14} /> 复制诊断摘要
            </button>
            <button
              className="secondary"
              onClick={() => void run(async () => setPath(await api.exportReport(report.generated_at)))}
            >
              <Download size={14} /> 导出诊断文件
            </button>
          </div>
          {path && (
            <p className="export-path" role="status">
              已保存到 {path}
            </p>
          )}
        </>
      )}
    </Page>
  )
}
