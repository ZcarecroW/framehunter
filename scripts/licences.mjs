// Collects the licence texts of everything that is linked or bundled into the program, for the file that is installed
// with it: pnpm tools. MIT, BSD and Apache all ask for that. Icons, fonts and PresentMon: THIRD-PARTY.md.
import { execFileSync, execSync } from 'node:child_process'
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'

const root = resolve(import.meta.dirname, '..')
const target = join(root, 'src-tauri/tools/LICENCES.txt')

/** The licence files of a package. Of "MIT OR Apache-2.0" the shorter one is chosen: MIT. */
function texts(folder) {
  if (!existsSync(folder)) return []
  const files = readdirSync(folder).filter((name) => /^(licen[cs]e|copying|notice|copyright|unlicen[cs]e)/i.test(name) && !/\.(rs|js|ts|html|json|spdx)$/i.test(name))
  const mit = files.filter((name) => /mit/i.test(name))
  const chosen = mit.length ? [...mit, ...files.filter((name) => /^(notice|copyright)/i.test(name))] : files
  return chosen.flatMap((name) => {
    try {
      return [readFileSync(join(folder, name), 'utf8').replaceAll('\r\n', '\n').trim()]
    } catch {
      return [] // a folder called "licenses"
    }
  })
}

// Rust: only what is linked, without build scripts and test helpers
const metadata = JSON.parse(
  execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', 'x86_64-pc-windows-msvc', '--manifest-path', join(root, 'src-tauri/Cargo.toml')], {
    maxBuffer: 1 << 28,
    encoding: 'utf8',
  }),
)
const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]))
const linked = new Set()
const open = [metadata.resolve.root]
while (open.length) {
  const id = open.pop()
  if (linked.has(id)) continue
  linked.add(id)
  for (const dep of nodes.get(id)?.deps ?? []) if (dep.dep_kinds.some((kind) => kind.kind === null)) open.push(dep.pkg)
}
const packages = metadata.packages
  .filter((one) => linked.has(one.id) && one.source !== null)
  .map((one) => ({ name: `${one.name} ${one.version}`, licence: one.license ?? 'see its source', from: one.repository, texts: texts(dirname(one.manifest_path)) }))

const web = JSON.parse(execSync('pnpm licenses list --prod --json', { cwd: root, maxBuffer: 1 << 28, encoding: 'utf8' }))
for (const [licence, list] of Object.entries(web))
  for (const one of list) packages.push({ name: `${one.name} ${one.versions.join(', ')}`, licence, from: one.homepage, texts: texts(one.paths[0]) })

// The same text only once
const groups = new Map()
const bare = []
for (const one of packages.sort((a, b) => a.name.localeCompare(b.name))) {
  if (!one.texts.length) bare.push(`${one.name} (${one.licence}) ${one.from ?? ''}`.trim())
  for (const text of one.texts) {
    const key = text.replace(/\s+/g, ' ').toLowerCase()
    const group = groups.get(key) ?? { text, names: [] }
    if (!group.names.includes(one.name)) group.names.push(one.name)
    groups.set(key, group)
  }
}
const line = '-'.repeat(100)
const parts = [...groups.values()].map(({ text, names }) => `${line}\n${names.join('\n')}\n${line}\n\n${text}\n`)
const intro = `FrameHunter is built on the work of these ${packages.length} projects. Their licences:\n`
const rest = `${line}\nWithout a licence file of their own; the licence they name is in brackets\n${line}\n\n${bare.join('\n')}\n`
mkdirSync(dirname(target), { recursive: true })
const content = `${intro}\n${parts.join('\n')}\n${rest}`
if (!existsSync(target) || readFileSync(target, 'utf8') !== content) writeFileSync(target, content)
console.log(`${packages.length} packages, ${groups.size} licence texts, ${bare.length} without one, ${Math.round(content.length / 1024)} KB`)
