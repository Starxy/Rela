import { expect, test } from 'vitest'
import { validCredential } from './credential'
test('只接受规范 Base64 编码的 32 字节凭据，允许首尾空白', () => {
  const key = btoa('x'.repeat(32))
  expect(validCredential('  ' + key + '\n')).toBe(true)
  expect(validCredential('\uFEFF ' + key + '\r\n')).toBe(true)
  for (const bad of ['', key.slice(1), key + '=', btoa('x'.repeat(31)), '!'.repeat(44)]) expect(validCredential(bad)).toBe(false)
})
