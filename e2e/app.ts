// Shared steps for the E2E specs. Every spec starts with a fresh fake game and fresh app data (wdio.conf.ts), so the
// first-start dialog (WelcomeDialog.vue) is open when a spec begins.
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { $, browser } from '@wdio/globals'

const world = process.env.FRAMEHUNTER_WORLD!

/** A file of the fake game, `null` = not there. */
export const file = (...path: string[]) => (existsSync(join(world, ...path)) ? readFileSync(join(world, ...path), 'latin1') : null)
export const inWorld = (...path: string[]) => join(world, ...path)
/** The newer one of the two recordings that every fresh world has. */
const recording = () =>
  readdirSync(join(world, 'recordings'))
    .sort()
    .pop()!
    .replace('.json', '')

/** Waits for the app, then completes the welcome dialog if it is open. */
export async function passWelcome() {
  await $('[data-testid="play-card"]').waitForExist({ timeout: 30000 })
  const welcome = $('[data-testid="welcome-dialog"]')
  if (await welcome.isExisting()) {
    await $('[data-testid="welcome-start"]').click()
    await welcome.waitForExist({ reverse: true })
  }
}

/** Every screen of the app: address, test id that is there when it has loaded. New ones belong here: the specs go through them. */
export const screens = () =>
  [
    ['/', 'home-page'],
    ['/switches', 'autopilot'],
    ['/switches?view=all', 'row-lighting'],
    ['/switches?view=outside', 'row-nvidia-power'],
    ['/stutters', 'record-card'],
    [`/stutters/${recording()}`, 'causes'],
    ['/mods', 'sdk-card'],
    ['/mods?view=find', 'mod-database'],
    ['/care', 'pc-check'],
    ['/care?view=crashes', 'crashes'],
    ['/care?view=saves', 'saves'],
    ['/care?view=clean', 'space-old'],
    ['/myths', 'myths-page'],
    ['/history', 'history-page'],
    ['/settings', 'settings-page'],
  ] as const

export async function go(path: string, testid: string) {
  await browser.execute((p) => {
    window.location.hash = p
  }, `#${path}`)
  await $(`[data-testid="${testid}"]`).waitForDisplayed()
}

/** Calls a Tauri command the frontend's capability allows (e.g. a plugin's getter). */
export function invoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  return browser.execute((c, a) => window.__TAURI_INTERNALS__.invoke(c, a), cmd, args) as Promise<T>
}

/** Files dropped on the window, as Windows reports them. */
export const drop = (paths: string[]) =>
  invoke('plugin:event|emit', { event: 'tauri://drag-drop', payload: { paths, position: { x: 400, y: 300 } } })
