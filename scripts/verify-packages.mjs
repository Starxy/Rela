import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import path from 'node:path'
import {
  artifactDir,
  hash,
  payload,
  portableName,
  setupName,
  sevenZip,
  sums,
} from './package-layout.mjs'

function entries(archive) {
  const info = sevenZip(['l', '-slt', '-ba', '-sccUTF-8', archive], { encoding: 'utf8' }).trim()
  const names = new Map()
  for (const record of info.split(/\r?\n\s*\r?\n/)) {
    const props = new Map(
      record.split(/\r?\n/).map((line) => {
        const split = line.indexOf(' = ')
        return [line.slice(0, split), line.slice(split + 3)]
      }),
    )
    const name = props.get('Path')?.replaceAll('\\', '/')
    assert(
      name &&
        !name.startsWith('/') &&
        !name.includes(':') &&
        !name.split('/').some((part) => !part || part === '.' || part === '..'),
      '非法归档路径',
    )
    assert(!props.get('Symbolic Link') && !props.get('Hard Link'), '归档内出现链接')
    if (props.get('Folder') === '+' || props.get('Attributes')?.startsWith('D')) continue
    const key = name.toLowerCase()
    assert(!names.has(key), '归档内出现重复路径 ' + name)
    names.set(key, name)
  }
  return names
}
function bytes(archive, name) {
  return sevenZip(['x', '-so', '-spd', archive, name])
}
function shared(archive, listed, expected) {
  for (const [name, source] of expected) {
    const key = name.toLowerCase()
    const stored = listed.get(key)
    assert(stored, '缺少 ' + name)
    assert.equal(hash(bytes(archive, stored)), hash(source), name + ' 与经验证的构建输入不一致')
    listed.delete(key)
  }
}

const sources = await payload()
const installer = path.join(artifactDir, setupName)
const portable = path.join(artifactDir, portableName)
const outer = sums([
  [setupName, await readFile(installer)],
  [portableName, await readFile(portable)],
])
assert.equal(await readFile(path.join(artifactDir, 'SHA256SUMS.txt'), 'utf8'), outer, '发行包摘要不一致')

const zip = entries(portable)
const portableFiles = new Map(sources)
portableFiles.set('portable.txt', Buffer.alloc(0))
portableFiles.set('SHA256SUMS.txt', Buffer.from(sums(portableFiles)))
shared(portable, zip, portableFiles)
assert.deepEqual([...zip.keys()], [], '绿色包额外文件')

const nsis = entries(installer)
// Tauri stamps the installation type while bundling and restores the original
// executable afterwards. Reproduce only those three bytes for the NSIS comparison.
const installedApp = Buffer.from(sources.get('Rela.exe'))
const marker = Buffer.from('__TAURI_BUNDLE_TYPE_VAR_UNK')
const offset = installedApp.indexOf(marker)
assert(offset >= 0 && installedApp.lastIndexOf(marker) === offset, '缺少唯一的 Tauri 分发标记')
installedApp.write('NSS', offset + marker.length - 3, 3, 'ascii')
const installedFiles = new Map(sources)
installedFiles.set('Rela.exe', installedApp)
shared(installer, nsis, installedFiles)
const helper = nsis.get('$pluginsdir/rela-maintenance.exe')
assert(helper, '安装器缺少维护程序')
assert.equal(hash(bytes(installer, helper)), hash(installedApp), '安装器维护程序不匹配')
nsis.delete('$pluginsdir/rela-maintenance.exe')
const tooling = new Set([
  '$pluginsdir/modern-wizard.bmp',
  'uninstall.exe',
  '$pluginsdir/system.dll',
  '$pluginsdir/nsdialogs.dll',
  '$pluginsdir/nsis_tauri_utils.dll',
  '$pluginsdir/startmenu.dll',
  '$pluginsdir/nsisdl.dll',
])
for (const name of nsis.keys()) assert(tooling.has(name), '安装包额外文件 ' + name)
console.log(
  '主程序分发标记、三个引擎组件、许可证、包内文件白名单与 SHA256SUMS 校验通过。',
)
