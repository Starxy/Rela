import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, expect, test, vi } from 'vitest'
import { api } from '../services/actions'
import { DiagnosticsView } from './DiagnosticsView'
vi.mock('../services/actions', () => ({
  api: { diagnose: vi.fn(), copyReport: vi.fn(), exportReport: vi.fn() },
}))
afterEach(cleanup)
test('诊断页复制与导出使用屏幕上同一份报告', async () => {
  const generated_at = '2026-11-30T08:00:00Z'
  vi.mocked(api.diagnose).mockResolvedValue({
    generated_at,
    version: '0.2.0',
    checks: [{ title: '路由与网关', status: '正常', detail: '网关延迟 17 ms' }],
  })
  vi.mocked(api.exportReport).mockResolvedValue('data/logs/report.json')
  render(
    <DiagnosticsView
      back={vi.fn()}
      run={async (job) => {
        await job()
      }}
    />,
  )
  await screen.findByText('网关延迟 17 ms')
  fireEvent.click(screen.getByText('复制诊断摘要'))
  fireEvent.click(screen.getByText('导出诊断文件'))
  await screen.findByText(/data\/logs\/report.json/)
  expect(api.copyReport).toHaveBeenCalledWith(generated_at)
  expect(api.exportReport).toHaveBeenCalledWith(generated_at)
})
