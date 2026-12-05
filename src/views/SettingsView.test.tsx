import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { afterEach, expect, test, vi } from 'vitest'
import { api } from '../services/actions'
import type { Snapshot } from '../types/protocol'
import { SettingsView } from './SettingsView'

vi.mock('../services/actions', () => ({
  api: {
    save: vi.fn(),
    restore: vi.fn(),
    sync: vi.fn(),
    reconnect: vi.fn(),
    disconnect: vi.fn(),
    uninstall: vi.fn(),
    checkUpdate: vi.fn(),
    release: vi.fn(),
    paste: vi.fn(),
  },
}))

afterEach(() => {
  cleanup()
  vi.clearAllMocks()
})

const base: Snapshot = {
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
    device_name: 'LAB-PC',
    launch_at_login: true,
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
  default_peers: ['tcp://47.93.55.228:12010'],
  default_gateway: '192.168.200.10',
  effective: {
    network: 'lab201',
    peers: ['tcp://47.93.55.228:12010'],
    gateway: '192.168.200.10',
    resources: [],
  },
  has_credential: true,
  credential_error: null,
  synced_at: null,
  manifest_version: 2,
  sync_status: '已同步',
  syncing: false,
  pending_changes: false,
  availability: {},
  probing: false,
  version: '0.3.2',
  engine_version: '2.7.1',
}

const run = async (job: () => Promise<unknown>) => {
  await job()
}

test('网络名称可清空重填，且保存时按默认网络规范化', async () => {
  const key = btoa('m'.repeat(32))
  const { container } = render(<SettingsView data={base} back={vi.fn()} run={run} />)
  expect(container.querySelector('.row > .row-actions')).toBeTruthy()
  expect(container.querySelector('details.advanced > .advanced-body')).toBeTruthy()
  const net = screen.getByLabelText('网络名称') as HTMLInputElement
  expect(net.value).toBe('lab201')
  fireEvent.change(net, { target: { value: '' } })
  expect(net.value).toBe('')
  fireEvent.change(net, { target: { value: '  custom-lab  ' } })
  expect(net.value).toBe('  custom-lab  ')
  fireEvent.change(screen.getByLabelText(/连接凭据/), { target: { value: key } })
  fireEvent.click(screen.getByRole('button', { name: '保存' }))
  await vi.waitFor(() => expect(api.save).toHaveBeenCalledOnce())
  expect(api.save).toHaveBeenCalledWith(
    expect.objectContaining({ network_override: 'custom-lab' }),
    key,
  )
})

test('实验室跳板 IPv4 默认显示 Spark 地址并支持校验、去空白与自定义覆盖', async () => {
  const notify = vi.fn()
  render(<SettingsView data={base} back={vi.fn()} run={run} notify={notify} />)
  const gw = screen.getByLabelText(/实验室跳板 IPv4/) as HTMLInputElement
  const src = screen.getByLabelText(/配置源地址/) as HTMLInputElement
  expect(gw.value).toBe('192.168.200.10')

  fireEvent.change(gw, { target: { value: '10.0.0.999' } })
  fireEvent.click(screen.getByRole('button', { name: '保存' }))
  expect(api.save).not.toHaveBeenCalled()
  expect(screen.getByRole('alert').textContent).toContain('请输入有效的实验室跳板 IPv4 地址。')
  expect(notify).toHaveBeenCalledWith('请输入有效的实验室跳板 IPv4 地址。', true)

  fireEvent.change(gw, { target: { value: '  192.168.200.10  ' } })
  fireEvent.click(screen.getByRole('button', { name: '保存' }))
  await vi.waitFor(() => expect(api.save).toHaveBeenCalledOnce())
  expect(api.save).toHaveBeenLastCalledWith(
    expect.objectContaining({ gateway_ip: null }),
    null,
  )
  await screen.findByRole('button', { name: '保存' })

  fireEvent.change(gw, { target: { value: '  10.20.0.1  ' } })
  fireEvent.change(src, { target: { value: 'http://insecure.example/resources.json' } })
  fireEvent.click(screen.getByRole('button', { name: '保存' }))
  expect(api.save).toHaveBeenCalledOnce()
  expect(screen.getByRole('alert').textContent).toContain('配置源地址必须以 https:// 开头。')

  fireEvent.change(src, { target: { value: '  https://lab.example/resources.json  ' } })
  fireEvent.click(screen.getByRole('button', { name: '保存' }))
  await vi.waitFor(() => expect(api.save).toHaveBeenCalledTimes(2))
  expect(api.save).toHaveBeenLastCalledWith(
    expect.objectContaining({
      gateway_ip: '10.20.0.1',
      custom_resources_url: 'https://lab.example/resources.json',
    }),
    null,
  )
})

test('恢复线上默认节点保留自定义网络，且外部设置更新与已连接保存提示准确', async () => {
  const custom: Snapshot = {
    ...base,
    connection: { ...base.connection, stage: 'connected' },
    settings: {
      ...base.settings,
      network_override: 'custom-net',
      peers_override: ['tcp://10.0.0.2:12010'],
      launch_at_login: true,
    },
    effective: {
      network: 'custom-net',
      peers: ['tcp://10.0.0.2:12010'],
      gateway: null,
      resources: [],
    },
  }
  const notices: (string | undefined)[] = []
  const captureRun = async (job: () => Promise<unknown>, success?: string) => {
    await job()
    notices.push(success)
  }
  const view = render(<SettingsView data={custom} back={vi.fn()} run={captureRun} />)
  fireEvent.click(screen.getByRole('button', { name: '恢复线上默认节点' }))
  await vi.waitFor(() => expect(api.restore).toHaveBeenCalledOnce())
  expect((screen.getByLabelText('网络名称') as HTMLInputElement).value).toBe('custom-net')

  // Simulate backend updating launch_at_login to false (e.g. after Uninstall);
  // untouched draft field must reconcile and not re-enable autostart on next Save.
  view.rerender(
    <SettingsView
      data={{
        ...custom,
        settings: { ...custom.settings, launch_at_login: false, peers_override: null },
        effective: { ...custom.effective, peers: custom.default_peers },
      }}
      back={vi.fn()}
      run={captureRun}
    />,
  )
  const autoLogin = screen.getByRole('switch', { name: '开机自动启动' }) as HTMLInputElement
  expect(autoLogin.checked).toBe(false)

  // Toggling auto_connect while connected does not change network/tunnel settings.
  fireEvent.click(screen.getByRole('switch', { name: '启动后自动连接' }))
  fireEvent.click(screen.getByRole('button', { name: '保存' }))
  await vi.waitFor(() => expect(api.save).toHaveBeenCalledOnce())
  expect(api.save).toHaveBeenCalledWith(
    expect.objectContaining({
      launch_at_login: false,
      auto_connect: true,
      network_override: 'custom-net',
      peers_override: null,
    }),
    null,
  )
  await vi.waitFor(() => expect(notices.at(-1)).toBe('设置已保存'))
})
