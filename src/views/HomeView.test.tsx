import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, expect, test, vi } from 'vitest'
import { HomeView } from './HomeView'
import { OnboardingView } from './OnboardingView'
import { ResourcesView } from './ResourcesView'
import { api } from '../services/actions'
import type { Snapshot } from '../types/protocol'

vi.mock('../services/actions', () => ({
  api: {
    copy: vi.fn(),
    disconnect: vi.fn(),
    connect: vi.fn(),
    reconnect: vi.fn(),
    onboard: vi.fn(),
    paste: vi.fn(),
    open: vi.fn(),
    probe: vi.fn(),
  },
}))
afterEach(() => {
  cleanup()
  vi.clearAllMocks()
})
const data: Snapshot = {
  update: null,
  resources_ready: false,
  revision: 1,
  connection: {
    stage: 'idle',
    virtual_ip: null,
    target: null,
    latency_ms: null,
    method: null,
    gateway_online: null,
    error: null,
    active_peers: [],
  },
  settings: {
    schema_version: 1,
    device_name: 'DESK-2',
    launch_at_login: false,
    auto_connect: false,
    network_override: null,
    peers_override: null,
    private_mode: true,
    disable_p2p: true,
    gateway_ip: null,
    custom_resources_url: null,
    ignored_release_version: null,
  },
  default_network: 'lab201',
  default_peers: [],
  effective: { network: 'lab201', peers: [], resources: [] },
  has_credential: false,
  credential_error: null,
  synced_at: null,
  manifest_version: null,
  sync_status: '等待同步',
  pending_changes: false,
  availability: {},
  probing: false,
  version: '0.2.0',
  engine_version: '2.7.1',
}
const run = async (job: () => Promise<unknown>) => {
  await job()
}
test('首次引导离线可用，从剪贴板校验并一步保存连接', async () => {
  const key = btoa('k'.repeat(32))
  vi.mocked(api.paste).mockResolvedValue(key)
  render(<OnboardingView data={data} run={run} />)
  expect((screen.getByLabelText('设备名称') as HTMLInputElement).value).toBe('DESK-2')
  expect(document.querySelector('details')?.open).toBe(false)
  fireEvent.change(screen.getByLabelText(/连接凭据/), { target: { value: 'invalid' } })
  expect(screen.getByText(/凭据格式不正确/)).toBeTruthy()
  fireEvent.click(screen.getByRole('button', { name: '从剪贴板粘贴' }))
  await vi.waitFor(() => expect((screen.getByLabelText(/连接凭据/) as HTMLInputElement).value).toBe(key))
  fireEvent.click(screen.getByRole('button', { name: '保存并立即连接' }))
  expect(api.onboard).toHaveBeenCalledWith(key, 'DESK-2', null, null)
})
test('等待虚拟网卡时能取消，真实连接后能复制 IP', async () => {
  const view = render(
    <HomeView
      data={{ ...data, connection: { ...data.connection, stage: 'waiting_tun' } }}
      go={vi.fn()}
      run={run}
    />,
  )
  expect(screen.getByText(/正在等待虚拟网卡就绪/)).toBeTruthy()
  expect(screen.getByText('网卡').closest('li')?.getAttribute('aria-current')).toBe('step')
  expect(screen.getAllByText('已就绪')).toHaveLength(3)
  fireEvent.click(screen.getByRole('button', { name: '取消连接' }))
  expect(api.disconnect).toHaveBeenCalledOnce()
  view.rerender(
    <HomeView
      data={{ ...data, connection: { ...data.connection, stage: 'connected', virtual_ip: '10.20.1.4' } }}
      go={vi.fn()}
      run={run}
    />,
  )
  expect(screen.getAllByText('已就绪')).toHaveLength(4)
  fireEvent.click(screen.getByRole('button', { name: '复制虚拟 IP 10.20.1.4' }))
  expect(api.copy).toHaveBeenCalledWith('10.20.1.4')
  view.rerender(<HomeView data={data} go={vi.fn()} run={run} />)
  expect(screen.getAllByText('未确认')).toHaveLength(4)
})
test('资源统计只采用当前清单内已返回的探测结果', () => {
  const network = {
    ...data,
    connection: { ...data.connection, stage: 'connected' as const },
    resources_ready: true,
    effective: { ...data.effective, resources: [
      { id: 'new', name: '新目录', kind: 'ssh' as const, address: '::1', port: 22, description: '' },
    ] },
  }
  const view = render(<HomeView data={{ ...network, availability: { old: true } }} go={vi.fn()} run={run} />)
  expect(screen.getByText('共 1 项')).toBeTruthy()
  view.rerender(<HomeView data={{ ...network, availability: { old: true, new: false } }} go={vi.fn()} run={run} />)
  expect(screen.getByText('0 / 1 可访问')).toBeTruthy()
})
test('SSH 资源可按描述或地址筛选，未连接时点击资源名称也能复制连接说明', () => {
  const resources = Array.from({ length: 7 }, (_, i) => ({
    id: String(i),
    name: 'Host ' + i,
    description: 'Room ' + i,
    kind: 'ssh' as const,
    address: '::1',
    port: 22,
  }))
  const view = render(
    <ResourcesView
      data={{ ...data, effective: { ...data.effective, resources } }}
      back={vi.fn()}
      run={run}
    />,
  )
  fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'Room 6' } })
  expect(screen.queryByText('Host 0')).toBeNull()
  expect(screen.queryByRole('button', { name: '打开' })).toBeNull()
  fireEvent.click(screen.getByRole('button', { name: '复制 Host 6 的 SSH 连接说明' }))
  expect(api.open).toHaveBeenCalledWith('6')
  fireEvent.change(screen.getByRole('searchbox'), { target: { value: ' [::1]:22 ' } })
  expect(screen.getAllByRole('article')).toHaveLength(7)
  fireEvent.change(screen.getByRole('searchbox'), { target: { value: 'Room 6' } })
  view.rerender(<ResourcesView
    data={{ ...data, effective: { ...data.effective, resources: resources.slice(0, 2) } }}
    back={vi.fn()} run={run}
  />)
  expect(screen.queryByRole('searchbox')).toBeNull()
  expect(screen.getAllByRole('article')).toHaveLength(2)
})

test('Web 资源离线可复制地址，连接后可打开', () => {
  const web = { id: 'web', name: '门户', description: '', kind: 'web' as const, address: 'https://lab.example', port: null }
  const snapshot = { ...data, effective: { ...data.effective, resources: [web] } }
  const view = render(<ResourcesView data={snapshot} back={vi.fn()} run={run} />)
  expect((screen.getByRole('button', { name: '打开' }) as HTMLButtonElement).disabled).toBe(true)
  fireEvent.click(screen.getByRole('button', { name: '复制 门户 地址' }))
  expect(api.copy).toHaveBeenCalledWith(web.address)
  view.rerender(<ResourcesView data={{ ...snapshot, resources_ready: true }} back={vi.fn()} run={run} />)
  fireEvent.click(screen.getByRole('button', { name: '打开' }))
  expect(api.open).toHaveBeenCalledWith(web.id)
})
