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
    sync: vi.fn(),
    reloadCredential: vi.fn(),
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
  default_gateway: '192.168.200.10',
  effective: { network: 'lab201', peers: [], gateway: '192.168.200.10', resources: [] },
  has_credential: false,
  credential_error: null,
  synced_at: null,
  manifest_version: 2,
  sync_status: '等待同步',
  syncing: false,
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
  expect(document.querySelector('details.advanced > .advanced-body')).toBeTruthy()
  fireEvent.change(screen.getByLabelText(/连接凭据/), { target: { value: 'invalid' } })
  expect(screen.getByText(/凭据格式不正确/)).toBeTruthy()
  fireEvent.click(screen.getByRole('button', { name: '从剪贴板粘贴' }))
  await vi.waitFor(() => expect((screen.getByLabelText(/连接凭据/) as HTMLInputElement).value).toBe(key))
  fireEvent.click(screen.getByRole('button', { name: '保存并立即连接' }))
  expect(api.onboard).toHaveBeenCalledWith(key, 'DESK-2', null, null)
})
test('引导页支持密钥库锁定时重试读取凭据，且清空高级选项提交 null', async () => {
  const key = btoa('z'.repeat(32))
  const locked: Snapshot = {
    ...data,
    settings: { ...data.settings, network_override: 'old-net', peers_override: ['tcp://1.2.3.4:1'] },
    effective: { ...data.effective, network: 'old-net', peers: ['tcp://1.2.3.4:1'] },
    credential_error: { code: 'keyring_unavailable', message: '无法访问系统密钥库，请先登录桌面并解锁密钥库。' },
  }
  render(<OnboardingView data={locked} run={run} />)
  expect(screen.getByRole('alert').textContent).toContain('无法访问系统密钥库')
  fireEvent.click(screen.getByRole('button', { name: '重试读取凭据' }))
  expect(api.reloadCredential).toHaveBeenCalledOnce()

  fireEvent.change(screen.getByLabelText(/连接凭据/), { target: { value: key } })
  fireEvent.change(screen.getByLabelText('网络名称'), { target: { value: '   ' } })
  fireEvent.change(screen.getByLabelText('连接节点'), { target: { value: ' \n ' } })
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
      data={{
        ...data,
        connection: {
          ...data.connection,
          stage: 'connected',
          virtual_ip: '10.20.1.4',
          target: '192.168.200.10',
          latency_ms: 0,
          method: 'relay',
          gateway_online: true,
        },
      }}
      go={vi.fn()}
      run={run}
    />,
  )
  expect(screen.getAllByText('已就绪')).toHaveLength(4)
  expect(screen.getByText('实验室跳板')).toBeTruthy()
  expect(screen.getByText('在线')).toBeTruthy()
  expect(screen.getByText('<1 ms')).toBeTruthy()
  expect(screen.getByText('中继')).toBeTruthy()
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
  const old = { status: 'reachable' as const, elapsed_ms: 12 }
  const view = render(<HomeView data={{ ...network, availability: { old } }} go={vi.fn()} run={run} />)
  const resourceEntry = view.container.querySelector('.resource-entry.ready')
  expect(resourceEntry).toBeTruthy()
  expect(resourceEntry?.querySelector('.resource-entry-icon[aria-hidden="true"]')).toBeTruthy()
  expect(screen.getByText('共 1 项')).toBeTruthy()
  view.rerender(<HomeView data={{ ...network, availability: { old, new: { status: 'unreachable' } } }} go={vi.fn()} run={run} />)
  expect(screen.getByText('0 / 1 可访问')).toBeTruthy()
  view.rerender(<HomeView data={{ ...network, probing: true, availability: { old, new: { status: 'reachable', elapsed_ms: 4 } } }} go={vi.fn()} run={run} />)
  expect(screen.getByText('正在检测端口…')).toBeTruthy()
  view.rerender(<HomeView data={{ ...network, has_credential: false, pending_changes: true }} go={vi.fn()} run={run} />)
  expect(screen.getByText(/网络已切换/)).toBeTruthy()
  expect(screen.queryByRole('button', { name: '立即重连' })).toBeNull()
})

test('可离线同步清单，并在连接当前网络后按资源显示和重测 TCP 结果', () => {
  const resources = ['spark', 'h800'].map((id, i) => ({
    id, name: id, description: '', kind: 'ssh' as const, address: '192.168.200.10', port: i ? 42022 : 22,
  }))
  const snapshot: Snapshot = { ...data, effective: { ...data.effective, resources },
    availability: { spark: { status: 'reachable', elapsed_ms: 14 }, h800: { status: 'timed_out' } } }
  const page = (s: Snapshot) => <ResourcesView data={s} back={vi.fn()} run={run} />
  const view = render(page(snapshot))
  fireEvent.click(screen.getByRole('button', { name: '同步清单' }))
  fireEvent.click(screen.getByRole('button', { name: '重测端口' }))
  expect(api.sync).toHaveBeenCalledOnce()
  expect(api.probe).not.toHaveBeenCalled()
  expect(screen.getAllByText('连接后检测端口')).toHaveLength(2)
  const connected: Snapshot = { ...snapshot, connection: { ...snapshot.connection, stage: 'connected' } }
  view.rerender(page(connected))
  expect(screen.getAllByText('重新连接当前网络后检测')).toHaveLength(2)
  view.rerender(page({ ...connected, resources_ready: true }))
  expect(screen.getByText('TCP 可达 · 14 ms').closest('article')?.textContent).toContain('192.168.200.10:22')
  expect(screen.getByText('TCP 连接超时').closest('article')?.textContent).toContain('192.168.200.10:42022')
  fireEvent.click(screen.getByRole('button', { name: '重测端口' }))
  expect(api.probe).toHaveBeenCalledOnce()
  view.rerender(page({ ...connected, resources_ready: true, probing: true }))
  expect(screen.getAllByText('正在检测端口…')).toHaveLength(2)
  view.rerender(
    page({
      ...connected,
      resources_ready: true,
      syncing: true,
      availability: { spark: { status: 'reachable', elapsed_ms: 0 }, h800: { status: 'unreachable' } },
    }),
  )
  expect((screen.getByRole('button', { name: '同步清单' }) as HTMLButtonElement).disabled).toBe(true)
  expect(screen.getByText('TCP 可达 · <1 ms')).toBeTruthy()
  expect(screen.getByText('TCP 不可达').className).toContain('attention')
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
