// Gets the programs FrameHunter ships with, each pinned to one release and checked against its hash: pnpm tools
import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname } from 'node:path'

const tools = [
  {
    // Intel, MIT licence. The same version and hash stand in crates/core/src/measure/presentmon.rs
    file: 'src-tauri/tools/PresentMon.exe',
    url: 'https://github.com/GameTechDev/PresentMon/releases/download/v2.6.1/PresentMon-2.6.1-x64.exe',
    sha256: '809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a',
  },
]

const hash = (data) => createHash('sha256').update(data).digest('hex')

for (const { file, url, sha256 } of tools) {
  if (existsSync(file) && hash(readFileSync(file)) === sha256) continue
  const answer = await fetch(url)
  if (!answer.ok) throw new Error(`${url}: ${answer.status}`)
  const data = Buffer.from(await answer.arrayBuffer())
  if (hash(data) !== sha256) throw new Error(`${url} does not have the expected content`)
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(file, data)
  console.log(`${file} written`)
}
