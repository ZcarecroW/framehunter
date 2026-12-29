// The owner's part of a release: pnpm release:sign [v0.1.0-alpha.1]
// Takes the installer from the draft that .github/workflows/release.yml has made, checks GitHub's proof that exactly this
// workflow built it from exactly this tag, signs it with the updater key and adds latest.json. The key stays on this PC
// (~/.tauri/framehunter.key; TAURI_SIGNING_PRIVATE_KEY_PASSWORD if it has a password). Publishing is left to a person.
import { execFileSync } from 'node:child_process'
import { createHash, createPublicKey, verify } from 'node:crypto'
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const REPO = 'ZcarecroW/framehunter'
const root = resolve(import.meta.dirname, '..')
const read = (file) => JSON.parse(readFileSync(join(root, file), 'utf8'))
const tag = process.argv[2] ?? `v${read('package.json').version}`
const version = tag.replace(/^v/, '')
const key = process.env.FRAMEHUNTER_KEY ?? join(homedir(), '.tauri', 'framehunter.key')
// Thrown, so that the temporary folder goes away in any case
const fail = (message) => {
  throw new Error(message)
}
process.on('uncaughtException', (error) => {
  console.error(`release: ${error.message}`)
  process.exitCode = 1
})
const gh = (...args) => execFileSync('gh', args, { encoding: 'utf8' })

/**
 * Looks at the signature like an installed app will: made with the key it knows, for this file and this version. Minisign's
 * format: "ED", key id, Ed25519 signature of the file's BLAKE2b hash; the comment is signed together with that signature.
 */
function checkLikeAnApp(file, signature) {
  const parts = (text) => Buffer.from(text, 'base64').toString('utf8').trim().split(/\r?\n/)
  const known = Buffer.from(parts(read('src-tauri/tauri.conf.json').plugins.updater.pubkey)[1], 'base64')
  const [, main, comment, second] = parts(signature)
  const [seal, text] = [Buffer.from(main, 'base64'), comment.slice('trusted comment: '.length)]
  const spki = Buffer.concat([Buffer.from('302a300506032b6570032100', 'hex'), known.subarray(10)])
  const owner = createPublicKey({ key: spki, format: 'der', type: 'spki' })
  const hash = createHash('blake2b512').update(readFileSync(file)).digest()
  if (seal.toString('latin1', 0, 2) !== 'ED' || !seal.subarray(2, 10).equals(known.subarray(2, 10))) fail('signed with a key that installed apps do not know')
  if (!verify(null, hash, owner, seal.subarray(10))) fail('the signature does not belong to this file')
  if (!verify(null, Buffer.concat([seal.subarray(10), Buffer.from(text)]), owner, Buffer.from(second, 'base64'))) fail('the comment of the signature is not genuine')
  if (!text.split('\t').includes(`version:${version}`)) fail(`the signature does not name version ${version}`)
}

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
  checkLikeAnApp(installer, signature)

  const url = `https://github.com/${REPO}/releases/download/${tag}/${name}`
  const latest = { version, notes: release.body.trim(), pub_date: new Date().toISOString(), platforms: { 'windows-x86_64': { signature, url } } }
  writeFileSync(join(folder, 'latest.json'), `${JSON.stringify(latest, null, 2)}\n`)
  gh('release', 'upload', tag, '-R', REPO, '--clobber', `${installer}.sig`, join(folder, 'latest.json'))
  console.log(`Signed. Test the installer, then publish the draft: ${release.url}`)
} finally {
  rmSync(folder, { recursive: true, force: true })
}
