import { execFileSync } from 'node:child_process'
import { createHash, randomUUID } from 'node:crypto'
import { chmod, cp, mkdir, mkdtemp, readFile, readdir, realpath, rename, rm, writeFile } from 'node:fs/promises'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { verifyEnginePe } from './engine-pe.mjs'

const root = fileURLToPath(new URL('../', import.meta.url))
const lock = JSON.parse(await readFile(new URL('./engine-source.json', import.meta.url), 'utf8'))
const cache = path.join(root, 'target/downloads')
const build = path.join(root, 'target/easytier-build')
const engine = path.join(root, 'src-tauri/binaries/easytier')
const hash = bytes => createHash('sha256').update(bytes).digest('hex')
const run = (file, args, opts = {}) => execFileSync(file, args, { windowsHide: true, ...opts })
async function pinned(name, url, digest) {
  const dest = path.join(cache, name)
  if (hash(await readFile(dest).catch(() => Buffer.alloc(0))) === digest) return dest
  const tmp = dest + '.' + randomUUID()
  try {
    run('curl', ['-fLsS', '--proto', '=https', '--proto-redir', '=https', '--retry', '2', '--max-time', '240', '-o', tmp, url], { stdio: 'inherit' })
    if (hash(await readFile(tmp)) !== digest) throw new Error('下载内容摘要不匹配 ' + name)
    await rename(tmp, dest)
  } finally { await rm(tmp, { force: true }) }
  return dest
}
async function put(dest, bytes) {
  const tmp = dest + '.' + randomUUID()
  try { await writeFile(tmp, bytes, { flag: 'wx' }); await rename(tmp, dest) }
  finally { await rm(tmp, { force: true }) }
}
if (process.platform === 'linux' || process.platform === 'darwin') {
  const os = process.platform === 'darwin' ? 'macos' : 'linux'
  const arch = { x64: 'x86_64', arm64: 'aarch64' }[process.arch]
  const variant = (os === 'macos' ? 'osx' : os) + '-' + (arch === 'aarch64' ? 'aarch_64' : arch)
  const digest = lock.unix_protoc[variant]
  if (!digest) throw new Error('此平台没有受支持的引擎构建工具 ' + variant)
  const zip = 'protoc-32.1-' + variant + '.zip'
  const dest = path.join(root, 'src-tauri/binaries', os)
  await Promise.all([cache, dest, build].map(dir => mkdir(dir, { recursive: true })))
  const tag = 'v' + lock.version
  const [source, protoc] = await Promise.all([
    pinned('easytier-' + tag + '-source.tar.gz', 'https://codeload.github.com/EasyTier/EasyTier/tar.gz/refs/tags/' + tag, lock.source_sha256),
    pinned(zip, 'https://github.com/protocolbuffers/protobuf/releases/download/v32.1/' + zip, digest)
  ])
  const dir = await mkdtemp(path.join(build, 'unix-'))
  try {
    run('tar', ['-xzf', source, '--strip-components', '1', '-C', dir])
    run('patch', ['-p1', '-i', path.join(root, 'scripts/easytier/private-management.patch')], { cwd: dir, stdio: 'inherit' })
    await cp(path.join(root, 'scripts/easytier/local_management.rs'), path.join(dir, 'easytier/src/proto/rpc/local_management.rs'))
    const tools = path.join(dir, 'protoc')
    run('unzip', ['-qo', protoc, '-d', tools])
    const target = process.env.RELA_ENGINE_TARGET || path.join(build, 'cargo-' + variant)
    const env = { ...process.env, CARGO_TARGET_DIR: target, PROTOC: path.join(tools, 'bin/protoc'),
      PROTOC_INCLUDE: path.join(tools, 'include'), CARGO_PROFILE_RELEASE_LTO: 'thin', CARGO_PROFILE_RELEASE_CODEGEN_UNITS: '16' }
    run('cargo', ['+stable', 'build', '--release', '--locked', '-p', 'easytier', '--bin', 'easytier-core', '--bin', 'easytier-cli',
      '--no-default-features', '--features', lock.features.join(',')], { cwd: dir, env, stdio: 'inherit' })
    const files = {}
    for (const file of ['easytier-core', 'easytier-cli']) {
      const bytes = await readFile(path.join(target, 'release', file))
      const executable = path.join(dest, file)
      await put(executable, bytes)
      await chmod(executable, 0o755)
      const version = run(executable, ['--version'], { encoding: 'utf8', timeout: 5000 })
      if (!version.includes(lock.version)) throw new Error('网络引擎版本校验失败')
      files[file] = hash(bytes)
    }
    await put(path.join(dest, 'engine-lock.json'), JSON.stringify({ version: lock.version, commit: lock.commit, arch, private_rpc: 1, files }))
  } finally {
    if (path.dirname(await realpath(dir)) === await realpath(build)) await rm(dir, { recursive: true, force: true })
  }
  console.log('已构建并校验 ' + os + '-' + arch + ' 网络引擎。')
  process.exit(0)
}
if (process.platform !== 'win32' || process.arch !== 'x64') throw new Error('此平台没有可用的网络引擎。')
await Promise.all([cache, build, engine].map(dir => mkdir(dir, { recursive: true })))
const tag = 'v' + lock.version
const releaseName = 'easytier-windows-x86_64-' + tag + '.zip'
const [source, release, protoc, vcArchive, yyArchive] = await Promise.all([
  pinned('easytier-' + tag + '-source.tar.gz', 'https://codeload.github.com/EasyTier/EasyTier/tar.gz/refs/tags/' + tag, lock.source_sha256),
  pinned(releaseName, 'https://github.com/EasyTier/EasyTier/releases/download/' + tag + '/' + releaseName, lock.release_sha256),
  pinned('protoc-32.1-win64.zip', 'https://github.com/protocolbuffers/protobuf/releases/download/v32.1/protoc-32.1-win64.zip', lock.protoc_sha256),
  pinned('vc-ltl.7z', 'https://github.com/Chuyu-Team/VC-LTL5/releases/download/v5.2.2/VC-LTL-Binary.7z', lock.vc_ltl_sha256),
  pinned('yy-thunks.zip', 'https://github.com/Chuyu-Team/YY-Thunks/releases/download/v1.1.7/YY-Thunks-Objs.zip', lock.yy_thunks_sha256)
])
// Extract fresh verified sources. The separate Cargo target dir retains incremental build products.
const sourceDir = await mkdtemp(path.join(build, 'source-'))
const toolDir = path.join(build, 'protoc')
const vc = path.join(build, 'vc-ltl')
const yy = path.join(build, 'yy-thunks')
const target = path.join(build, 'cargo-target')
try {
  const links = ['LICENSE', 'README.md', 'README_CN.md', 'assets']
  run('tar', ['-xf', source, '--strip-components', '1', ...links.map(name => '--exclude=*/easytier/' + name), '-C', sourceDir])
  for (const name of links) await cp(path.join(sourceDir, name), path.join(sourceDir, 'easytier', name), { recursive: true })
  const rpcSource = path.join(root, 'scripts/easytier-windows')
  run('git', ['apply', path.join(rpcSource, 'dynamic-rpc.patch')], {
    cwd: sourceDir, env: { ...process.env, GIT_CEILING_DIRECTORIES: build }, stdio: 'inherit',
  })
  await cp(path.join(rpcSource, 'rela_windows_rpc.rs'), path.join(sourceDir, 'easytier/src/rela_windows_rpc.rs'))
  for (const dir of [toolDir, vc, yy]) {
    await rm(dir, { recursive: true, force: true })
    await mkdir(dir, { recursive: true })
  }
  run('tar', ['-xf', protoc, '-C', toolDir])
  for (const [archive, dir] of [[vcArchive, vc], [yyArchive, yy]]) run('7z', ['x', '-y', '-o' + dir, archive])
  const env = { ...process.env, PROTOC: path.join(toolDir, 'bin/protoc.exe'), PROTOC_INCLUDE: path.join(toolDir, 'include'), CARGO_TARGET_DIR: target,
    VC_LTL: vc, YY_THUNKS: yy, GIT_CEILING_DIRECTORIES: build, CARGO_PROFILE_RELEASE_LTO: 'thin', CARGO_PROFILE_RELEASE_CODEGEN_UNITS: '16' }
  run('cargo', ['+stable', 'build', '--locked', '--release', '--target', 'x86_64-pc-windows-msvc', '-p', 'easytier', '--bin', 'easytier-core', '--bin', 'easytier-cli',
    '--no-default-features', '--features', lock.features.join(',')], { cwd: sourceDir, env, stdio: 'inherit' })
  const files = {}
  for (const name of ['easytier-core.exe', 'easytier-cli.exe', 'wintun.dll']) {
    const bytes = name === 'wintun.dll' ? run('tar', ['-xOf', release, 'easytier-windows-x86_64/wintun.dll']) : await readFile(path.join(target, 'x86_64-pc-windows-msvc/release', name))
    files[name] = hash(bytes)
    if (name.endsWith('.exe')) verifyEnginePe(bytes)
    if (name === 'wintun.dll' && files[name] !== lock.wintun_sha256) throw new Error('Wintun 摘要不匹配')
    await put(path.join(engine, name), bytes)
  }
  if ((await readdir(engine)).sort().join() !== Object.keys(files).sort().join()) throw new Error('引擎目录包含清单之外的文件')
  for (const name of ['easytier-core.exe','easytier-cli.exe']) {
    const version = run(path.join(engine, name), ['--version'], { cwd: engine, encoding: 'utf8', timeout: 5000 })
    if (!version.includes(lock.version)) throw new Error('网络引擎版本校验失败')
  }
  await put(path.join(engine, '../engine-lock.json'), JSON.stringify({ version: lock.version, commit: lock.commit, arch: 'x86_64', dynamic_rpc: 1, files }))
  console.log('EasyTier 源码构建和三个运行时组件校验通过。')
} finally {
  if (path.dirname(await realpath(sourceDir)) === await realpath(build)) await rm(sourceDir, { recursive: true, force: true })
}
