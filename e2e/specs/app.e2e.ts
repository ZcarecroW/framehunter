import { $, browser, expect } from '@wdio/globals'
import { passWelcome } from '../app.ts'

describe('fabula starter', () => {
  before(passWelcome)

  it('shows system info coming from Rust', async () => {
    const info = await $('[data-testid="system-info"]')
    await info.waitForDisplayed()
    await expect(info).toHaveText(expect.stringContaining('2.13'))
  })

  it('runs the demo job and reports completion through the channel', async () => {
    const start = await $('[data-testid="start-job"]')
    await start.scrollIntoView()
    await start.click()
    const finished = await $('[data-testid="job-finished"]')
    await finished.waitForDisplayed({ timeout: 20000 })
    await expect(finished).toHaveText(expect.stringMatching(/\d+ ms/))
  })

  it('navigates to the settings page', async () => {
    await browser.execute(() => {
      window.location.hash = '#/settings'
    })
    await expect($('[data-testid="settings-page"]')).toBeDisplayed()
  })

  it('collected no uncaught errors in the webview', async () => {
    // src/lib/errorCollector.ts: window errors, unhandled rejections, Vue and Vue Router errors.
    expect(await browser.execute(() => window.__fabulaErrors)).toEqual([])
    // Self-test: the collector listens in this window - else "empty" proves nothing. Errors from
    // WebDriver-injected code are "muted" ("Script error.") and muted rejections fire no
    // `unhandledrejection`, so only a thrown error can be probed from here.
    await browser.execute(() => {
      setTimeout(() => {
        throw new Error('e2e probe')
      })
    })
    await browser.waitUntil(async () => (await browser.execute(() => window.__fabulaErrors?.length)) === 1, {
      timeoutMsg: 'error collector missed the probe',
    })
  })
})
