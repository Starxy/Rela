import { execFileSync } from 'node:child_process'
import { mkdir, mkdtemp, readFile, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

if (process.platform === 'darwin') {
  const root = fileURLToPath(new URL('../', import.meta.url))
  const project = JSON.parse(await readFile(path.join(root, 'package.json'), 'utf8'))
  const app = path.join(root, 'target/release/bundle/macos/Rela.app')
  const work = await mkdtemp(path.join(tmpdir(), 'rela-pkg-'))
  try {
    const payload = path.join(work, 'root')
    const helper = path.join(payload, 'Library/PrivilegedHelperTools/com.starxy.rela.network')
    const apps = path.join(payload, 'Applications')
    const scripts = path.join(work, 'scripts')
    const artifacts = path.join(root, 'artifacts')
    for (const dir of [helper, apps, scripts, artifacts]) await mkdir(dir, { recursive: true })
    execFileSync('/usr/bin/ditto', [app, path.join(apps, 'Rela.app')])
    const plist = '/usr/libexec/PlistBuddy'
    const executable = execFileSync(plist, ['-c', 'Print :CFBundleExecutable', path.join(app, 'Contents/Info.plist')], { encoding: 'utf8' }).trim()
    const install = (source, dest) => execFileSync('/usr/bin/install', ['-m', '0755', source, dest])
    install(path.join(app, 'Contents/MacOS', executable), path.join(helper, 'rela'))
    for (const file of ['easytier-core', 'easytier-cli']) {
      install(path.join(app, 'Contents/Resources/engine', file), path.join(helper, file))
    }
    install(path.join(root, 'src-tauri/installer/macos/postinstall'), path.join(scripts, 'postinstall'))
    const components = path.join(work, 'components.plist')
    execFileSync('/usr/bin/pkgbuild', ['--analyze', '--root', payload, components])
    execFileSync(plist, ['-c', 'Set :0:BundleIsRelocatable false', components])
    const architecture = file => execFileSync('/usr/bin/lipo', ['-archs', file], { encoding: 'utf8' }).trim()
    const arch = architecture(path.join(helper, 'rela'))
    if (!['arm64', 'x86_64'].includes(arch) ||
        ['easytier-core', 'easytier-cli'].some(file => architecture(path.join(helper, file)) !== arch)) {
      throw new Error('应用与网络引擎必须使用相同的 macOS 目标架构')
    }
    const pkg = path.join(artifacts, 'Rela-' + project.version + '-macos-' + arch + '.pkg')
    execFileSync('/usr/bin/pkgbuild', ['--root', payload, '--component-plist', components,
      '--scripts', scripts, '--ownership', 'recommended', '--install-location', '/',
      '--identifier', 'com.starxy.rela.installer', '--version', project.version, pkg], { stdio: 'inherit' })
  } finally {
    await rm(work, { recursive: true, force: true })
  }
}
