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
    version: '0.3.2',
    checks: [
      { title: '路由与实验室跳板', status: '正常', level: 'ok', detail: '跳板延迟 17 ms' },
      { title: '实验室资源探测', status: '部分或全部不可达', level: 'attention', detail: '1 / 2 项资源端口可达（1 项超时）。' },
    ],
  })
  vi.mocked(api.exportReport).mockResolvedValue('data/logs/diagnostics-20261130-080000-deadbeef.json')
  render(
    <DiagnosticsView
      back={vi.fn()}
      run={async (job) => {
        await job()
      }}
    />,
  )
  await screen.findByText('跳板延迟 17 ms')
  expect(screen.getByText('1 项需关注')).toBeTruthy()
  fireEvent.click(screen.getByText('复制诊断摘要'))
  fireEvent.click(screen.getByText('导出诊断文件'))
  await screen.findByText(/diagnostics-20261130-080000-deadbeef\.json/)
  expect(api.copyReport).toHaveBeenCalledWith(generated_at)
  expect(api.exportReport).toHaveBeenCalledWith(generated_at)
})

test('诊断加载期间展示 5 行骨架占位并在完成后移除', async () => {
  let resolveReport!: (value: {
    generated_at: string
    version: string
    checks: { title: string; status: string; level: 'ok'; detail: string }[]
  }) => void
  vi.mocked(api.diagnose).mockReturnValue(
    new Promise((resolve) => {
      resolveReport = resolve
    }),
  )
  const { container } = render(
    <DiagnosticsView
      back={vi.fn()}
      run={async (job) => {
        await job()
      }}
    />,
  )
  expect(screen.getByRole('status').textContent).toContain('正在检查网络服务、节点与资源')
  const skeleton = container.querySelector('.checks-skeleton')
  expect(skeleton?.getAttribute('aria-hidden')).toBe('true')
  expect(container.querySelectorAll('.checks-skeleton .skeleton-row')).toHaveLength(5)
  resolveReport({
    generated_at: '2026-11-30T08:01:00Z',
    version: '0.3.3',
    checks: [{ title: '系统服务', status: '正常', level: 'ok', detail: '服务运行正常' }],
  })
  await screen.findByText('服务运行正常')
  expect(container.querySelector('.checks-skeleton')).toBeNull()
})
