import { createHash } from 'node:crypto'
import { execFileSync } from 'node:child_process'
import { readFile, readdir } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { verifyEnginePe } from './engine-pe.mjs'

export const root = fileURLToPath(new URL('../', import.meta.url))
export const artifactDir = path.join(root, 'artifacts')
export const releaseDir = path.join(root, 'target/release')
const project = JSON.parse(await readFile(path.join(root, 'package.json'), 'utf8'))
const engineSource = JSON.parse(await readFile(new URL('./engine-source.json', import.meta.url), 'utf8'))
const prefix = 'Rela-' + project.version + '-windows-x64'
export const setupName = prefix + '-setup.exe'
export const portableName = prefix + '-portable.zip'
export const nsisSource = path.join(
  releaseDir,
  'bundle/nsis',
  'Rela_' + project.version + '_x64-setup.exe',
)
export const engineNames = ['easytier-cli.exe', 'easytier-core.exe', 'wintun.dll']
export const hash = (bytes) => createHash('sha256').update(bytes).digest('hex')
export function sevenZip(args, options = {}) {
  return execFileSync('7z', args, { windowsHide: true, maxBuffer: 128 * 1024 * 1024, ...options })
}
export function sums(files) {
  return [...files]
    .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
    .map(([name, bytes]) => hash(bytes) + '  ' + name + '\n')
    .join('')
}
export async function payload() {
  const files = new Map()
  files.set('Rela.exe', await readFile(path.join(releaseDir, 'rela.exe')))
  const lock = JSON.parse(await readFile(path.join(root, 'src-tauri/binaries/engine-lock.json'), 'utf8'))
  if (
    lock.version !== engineSource.version ||
    lock.arch !== 'x86_64' ||
    lock.dynamic_rpc !== 1 ||
    Object.keys(lock.files).sort().join() !== engineNames.join()
  )
    throw new Error('引擎清单不匹配')
  const dir = path.join(root, 'src-tauri/binaries/easytier')
  if ((await readdir(dir)).sort().join() !== engineNames.join()) throw new Error('引擎目录存在意外文件')
  for (const name of engineNames) {
    const bytes = await readFile(path.join(dir, name))
    if (hash(bytes) !== lock.files[name]) throw new Error(name + ' 摘要不一致')
    if (name.endsWith('.exe')) verifyEnginePe(bytes)
    files.set('engine/' + name, bytes)
  }
  for (const name of [
    'THIRD-PARTY-NOTICES.md',
    ...[
      'EasyTier-LGPL-3.0.txt',
      'GPL-3.0.txt',
      'Wintun-LICENSE.txt',
      'Barlow-OFL.txt',
      'Frontend-LICENSES.txt',
    ].map((n) => 'third-party-licenses/' + n),
  ])
    files.set(name, await readFile(path.join(root, name)))
  for (const name of ['dynamic-rpc.patch', 'rela_windows_rpc.rs'])
    files.set('third-party-sources/easytier/' + name, await readFile(path.join(root, 'scripts/easytier-windows', name)))
  return files
}
