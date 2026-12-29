// The owner's part of a release: pnpm release:sign [v0.1.0-alpha.1]
// Takes the installer from the draft that .github/workflows/release.yml has made, checks GitHub's proof that exactly this
// workflow built it from exactly this tag, signs it with the updater key and adds latest.json. The key stays on this PC
// (~/.tauri/framehunter.key; TAURI_SIGNING_PRIVATE_KEY_PASSWORD if it has a password). Publishing is left to a person.
import { execFileSync } from 'node:child_process'
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const REPO = 'ZcarecroW/framehunter'
const root = resolve(import.meta.dirname, '..')
const read = (file) => JSON.parse(readFileSync(join(root, file), 'utf8'))
const tag = process.argv[2] ?? `v${read('package.json').version}`
const version = tag.replace(/^v/, '')
const key = process.env.FRAMEHUNTER_KEY ?? join(homedir(), '.tauri', 'framehunter.key')
const fail = (message) => {
  console.error(`release: ${message}`)
  process.exit(1)
}
const gh = (...args) => execFileSync('gh', args, { encoding: 'utf8' })

if (!existsSync(key)) fail(`the private key ${key} is missing - only the project owner can sign a release`)
const release = JSON.parse(gh('release', 'view', tag, '-R', REPO, '--json', 'isDraft,isPrerelease,body,url'))
if (!release.isDraft) fail(`${tag} is published already`)
if (release.isPrerelease !== version.includes('-')) fail(`${tag}: a version with a suffix has to be a pre-release, every other one not`)

const folder = mkdtempSync(join(tmpdir(), 'framehunter-release-'))
try {
  gh('release', 'download', tag, '-R', REPO, '--pattern', '*-setup.exe', '--dir', folder)
  const files = readdirSync(folder)
  const name = files[0]
  if (files.length !== 1 || !name.includes(`_${version}_`)) fail(`expected one installer of ${version}, found: ${files.join(', ')}`)
  const installer = join(folder, name)
  gh('attestation', 'verify', installer, '-R', REPO, '--signer-workflow', `${REPO}/.github/workflows/release.yml`, '--source-ref', `refs/tags/${tag}`, '--deny-self-hosted-runners')
  console.log(`${name}: built by GitHub from ${tag}`)

  const password = process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? ''
  const tauri = [join(root, 'node_modules/@tauri-apps/cli/tauri.js'), 'signer', 'sign', '-f', key, '-p', password, '--app-version', version, installer]
  execFileSync(process.execPath, tauri, { stdio: ['ignore', 'ignore', 'inherit'] })
  const signature = readFileSync(`${installer}.sig`, 'utf8').trim()
  // Installed apps refuse an update whose signature does not name its version (requireSignedVersion)
  if (!Buffer.from(signature, 'base64').toString('utf8').includes(`version:${version}`)) fail('the signature does not name the version')

  const url = `https://github.com/${REPO}/releases/download/${tag}/${name}`
  const latest = { version, notes: release.body.trim(), pub_date: new Date().toISOString(), platforms: { 'windows-x86_64': { signature, url } } }
  writeFileSync(join(folder, 'latest.json'), `${JSON.stringify(latest, null, 2)}\n`)
  gh('release', 'upload', tag, '-R', REPO, '--clobber', `${installer}.sig`, join(folder, 'latest.json'))
  console.log(`Signed. Test the installer, then publish the draft: ${release.url}`)
} finally {
  rmSync(folder, { recursive: true, force: true })
}
