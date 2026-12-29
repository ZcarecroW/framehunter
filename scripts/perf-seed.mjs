// The data folder for `pnpm perf`: the small fake game and some days of use, with the welcome dialog done. Without it
// the app would only show that it cannot find the game, and the numbers would be too good.
import { execFileSync } from 'node:child_process'
import { rmSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'

const root = resolve(import.meta.dirname, '..')
const folder = join(root, 'src-tauri/target/perf-seed')
rmSync(folder, { recursive: true, force: true })
execFileSync(join(root, 'crates/core/target/debug/examples/fake_game.exe'), [folder])
writeFileSync(join(folder, 'settings.json'), JSON.stringify({ welcomeDone: true }))
