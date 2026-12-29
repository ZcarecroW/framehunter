// Signs catalogue/catalogue.json with the updater key, so that installed apps accept it: pnpm catalogue:sign
// The private key stays in ~/.tauri; TAURI_SIGNING_PRIVATE_KEY_PASSWORD if it has a password.
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join } from 'node:path'

const list = 'catalogue/catalogue.json'
const key = process.env.FRAMEHUNTER_KEY ?? join(homedir(), '.tauri', 'framehunter.key')
if (!existsSync(key)) {
  console.error(`The private key ${key} is missing. Only the project owner can sign the list.`)
  process.exit(1)
}
JSON.parse(readFileSync(list, 'utf8')) // stops here when the list is broken
execFileSync(process.execPath, ['node_modules/@tauri-apps/cli/tauri.js', 'signer', 'sign', '-f', key, '-p', process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? '', list], {
  stdio: ['ignore', 'ignore', 'inherit'],
})
// Tauri wraps the standard minisign text in Base64
writeFileSync(`${list}.minisig`, Buffer.from(readFileSync(`${list}.sig`, 'utf8'), 'base64'))
rmSync(`${list}.sig`)
console.log(`${list}.minisig written`)
