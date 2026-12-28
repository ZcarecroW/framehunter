// Shared steps for the E2E specs. Every spec starts with fresh app data (wdio.conf.ts), so the
// first-start dialog (WelcomeDialog.vue) is open when a spec begins.
import { $, browser } from '@wdio/globals'

/** Waits for the app, then completes the welcome dialog if it is open. */
export async function passWelcome() {
  await $('[data-testid="system-info"]').waitForExist({ timeout: 30000 })
  const welcome = $('[data-testid="welcome-dialog"]')
  if (await welcome.isExisting()) {
    await $('[data-testid="welcome-start"]').click()
    await welcome.waitForExist({ reverse: true })
  }
}

/** Every screen of the app: address, test id of its page. New ones belong here: the specs go through them. */
export const screens = [
  ['/', 'home-page'],
  ['/settings', 'settings-page'],
] as const

/** Calls a Tauri command the frontend's capability allows (e.g. a plugin's getter). */
export function invoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  return browser.execute((c, a) => window.__TAURI_INTERNALS__.invoke(c, a), cmd, args) as Promise<T>
}
