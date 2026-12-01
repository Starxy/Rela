// Read the Windows loader import directory so an installed capture library cannot mask a dependency.
export function imports(bytes) {
  const pe = bytes.readUInt32LE(0x3c)
  if (bytes.toString('ascii', pe, pe + 4) !== 'PE\0\0' || bytes.readUInt16LE(pe + 4) !== 0x8664) throw new Error('预期 Windows x64 PE 文件')
  const optional = pe + 24
  if (bytes.readUInt16LE(optional) !== 0x20b) throw new Error('预期 PE32+ 映像')
  const count = bytes.readUInt16LE(pe + 6)
  const first = optional + bytes.readUInt16LE(pe + 20)
  function offset(rva) {
    for (let i = 0; i < count; i++) {
      const s = first + i * 40
      const delta = rva - bytes.readUInt32LE(s + 12)
      if (delta >= 0 && delta < bytes.readUInt32LE(s + 16)) return bytes.readUInt32LE(s + 20) + delta
    }
    throw new Error('PE 导入表偏移非法')
  }
  const names = []
  const rva = bytes.readUInt32LE(optional + 120)
  if (!rva) return names
  for (let p = offset(rva); bytes.readUInt32LE(p + 12); p += 20) {
    const start = offset(bytes.readUInt32LE(p + 12))
    const end = bytes.indexOf(0, start)
    if (end < start || end - start > 255) throw new Error('PE 导入名称非法')
    names.push(bytes.toString('ascii', start, end).toLowerCase())
  }
  return names
}
export function verifyEnginePe(bytes) {
  const unwanted = imports(bytes).find(name => /^(packet|wpcap|windivert.*)\.(dll|sys)$/.test(name))
  if (unwanted) throw new Error('网络引擎静态依赖 ' + unwanted)
}
