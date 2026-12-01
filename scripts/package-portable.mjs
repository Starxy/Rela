import { copyFile, mkdir, mkdtemp, readFile, realpath, rename, rm, writeFile } from 'node:fs/promises'
import path from 'node:path'
import {
  artifactDir,
  nsisSource,
  payload,
  portableName,
  root,
  setupName,
  sevenZip,
  sums,
} from './package-layout.mjs'

const files = await payload()
files.set('portable.txt', Buffer.alloc(0))
files.set('SHA256SUMS.txt', Buffer.from(sums(files)))
const parent = path.join(root, 'target')
const stage = await mkdtemp(path.join(parent, 'portable-'))
try {
  const content = path.join(stage, 'payload')
  for (const [name, bytes] of files) {
    const dest = path.join(content, name)
    await mkdir(path.dirname(dest), { recursive: true })
    await writeFile(dest, bytes, { flag: 'wx' })
  }
  const zip = path.join(stage, portableName)
  sevenZip(['a', '-tzip', '-mx=7', zip, ...files.keys()], { cwd: content })
  const installer = path.join(stage, setupName)
  await copyFile(nsisSource, installer)
  const checksums = sums([
    [setupName, await readFile(installer)],
    [portableName, await readFile(zip)],
  ])
  await writeFile(path.join(stage, 'SHA256SUMS.txt'), checksums)
  await mkdir(artifactDir, { recursive: true })
  for (const name of [setupName, portableName, 'SHA256SUMS.txt'])
    await rename(path.join(stage, name), path.join(artifactDir, name))
  console.log(artifactDir + '\n' + checksums)
} finally {
  if (path.dirname(await realpath(stage)) === (await realpath(parent)))
    await rm(stage, { recursive: true, force: true })
}
