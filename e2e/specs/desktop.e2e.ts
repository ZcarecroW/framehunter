// The fabula.vision desktop standard in the real window: first-start dialog, the
// system's title bar, the app's own context menu instead of the webview's, the app's own zoom.
import { $, $$, browser, expect } from '@wdio/globals'
import { invoke, passWelcome, screens } from '../app.ts'

const isMac = process.platform === 'darwin'

describe('desktop standard', () => {
  it('asks a few things on first start, and does not ask again', async () => {
    const welcome = $('[data-testid="welcome-dialog"]')
    await welcome.waitForDisplayed({ timeout: 30000 })
    await $('[data-testid="welcome-start"]').click()
    await welcome.waitForExist({ reverse: true })
    expect(await invoke('plugin:store|get', { rid: await storeRid(), key: 'welcomeDone' })).toEqual([true, true])
  })

  it('has the native title bar with the app name, and no second one in the page', async () => {
    await passWelcome()
    expect(await invoke('plugin:window|is_decorated', { label: 'main' })).toBe(true)
    expect(await invoke('plugin:window|title', { label: 'main' })).toBeTruthy()
    // the page starts right below it and fills the rest of the window
    const top = await browser.execute(() => document.querySelector('main, #app > *')!.getBoundingClientRect().top)
    expect(top).toBe(0)
  })

  it('stays on its own page: no foreign address, no second window', async () => {
    await passWelcome()
    const before = await browser.execute(() => location.href)
    await browser.execute(() => {
      window.open('https://example.com/')
      location.href = 'https://example.com/'
    })
    await browser.pause(1000)
    expect(await browser.execute(() => location.href)).toBe(before)
    expect(await browser.getWindowHandles()).toHaveLength(1)
  })

  it('shows no menu on chrome, and its own clipboard menu in text fields', async () => {
    await passWelcome()
    // A text field for the test (the starter has none); the page records whether the webview menu
    // was suppressed. No clipboard action here - E2E must not change the user's real clipboard
    // (Tauri's IPC cannot be intercepted from a test); copy/cut/paste: TextContextMenu.test.ts.
    await browser.execute(() => {
      const w = window as unknown as { __prevented: boolean }
      const input = Object.assign(document.createElement('input'), { value: 'hello', id: 'probe' })
      input.setAttribute('aria-label', 'probe')
      document.querySelector('[data-testid="play-card"]')!.before(input)
      window.addEventListener('contextmenu', (e) => (w.__prevented = e.defaultPrevented))
    })
    const prevented = () => browser.execute(() => (window as unknown as { __prevented: boolean }).__prevented)

    await $('[data-testid="play"]').click({ button: 'right' })
    await browser.pause(300)
    expect(await prevented()).toBe(true)
    expect(await $('[role="menu"]').isExisting()).toBe(false)

    // caret only: cut and copy are off, paste and select all on
    await browser.execute(() => document.querySelector<HTMLInputElement>('#probe')!.setSelectionRange(0, 0))
    await $('#probe').click({ button: 'right' })
    const menu = $('[role="menu"]')
    await menu.waitForDisplayed()
    expect(await prevented()).toBe(true)
    const items = $$('[role="menuitem"]')
    const disabled = await browser.execute(() => [...document.querySelectorAll('[role="menuitem"]')].map((i) => i.hasAttribute('data-disabled')))
    expect(disabled).toEqual([true, true, false, false])
    await items[3]!.click() // select all: focus and selection go back to the field
    await menu.waitForExist({ reverse: true })
    const selection = await browser.execute(() => {
      const input = document.querySelector<HTMLInputElement>('#probe')!
      return { focused: document.activeElement === input, start: input.selectionStart, end: input.selectionEnd }
    })
    expect(selection).toEqual({ focused: true, start: 0, end: 5 })
    await browser.execute(() => document.querySelector('#probe')?.remove())
  })

  it('cuts nothing off: every screen fits the window or scrolls', async function () {
    this.timeout(180_000)
    await passWelcome()
    // 100 % and the largest zoom (least room); the window keeps its E2E size.
    for (const zoom of [1, 2]) {
      await invoke('plugin:webview|set_webview_zoom', { label: 'main', value: zoom })
      for (const [path, testid] of screens()) {
        await browser.execute((p) => (window.location.hash = p), `#${path}`)
        await $(`[data-testid="${testid}"]`).waitForExist()
        await browser.pause(300) // layout after zoom/route change
        expect({ zoom, path, clipped: await clippedElements() }).toEqual({ zoom, path, clipped: [] })
      }
    }
    await invoke('plugin:webview|set_webview_zoom', { label: 'main', value: 1 })
    await browser.execute(() => (window.location.hash = '#/'))
  })

  it('zooms itself with Ctrl/⌘ + and 0, and remembers the level', async () => {
    await passWelcome()
    // Also while a text field has the focus - and after that field is gone (WebKit fires no blur then).
    await browser.execute(() => {
      const input = Object.assign(document.createElement('input'), { id: 'zoom-probe' })
      document.body.append(input)
      input.focus()
    })
    // Zoomed in, fewer CSS pixels fit.
    const width = () => browser.execute(() => window.innerWidth)
    const before = await width()
    await browser.keys([isMac ? 'Meta' : 'Control', '='])
    await browser.keys([isMac ? 'Meta' : 'Control'])
    await browser.waitUntil(async () => (await width()) < before, { timeoutMsg: 'zoom in had no effect' })
    expect(await invoke('plugin:store|get', { rid: await storeRid(), key: 'zoom' })).toEqual([1.1, true])
    await browser.execute(() => document.querySelector('#zoom-probe')?.remove())
    await browser.keys([isMac ? 'Meta' : 'Control', '0'])
    await browser.keys([isMac ? 'Meta' : 'Control'])
    await browser.waitUntil(async () => (await width()) === before, { timeoutMsg: 'zoom reset had no effect' })
  })
})

/**
 * Visible elements that end below or right of the window and have no scroll container to reach
 * them. Scrolls every scroll container to its end first.
 * It goes through `screens` (app.ts): every route of the app belongs there.
 */
function clippedElements() {
  return browser.execute(() => {
    const scrolls = (el: Element) => /auto|scroll/.test(getComputedStyle(el).overflowY + getComputedStyle(el).overflowX)
    for (const el of document.querySelectorAll('body *')) if (scrolls(el)) el.scrollTop = el.scrollHeight
    const found: string[] = []
    for (const el of document.querySelectorAll('body *')) {
      const r = el.getBoundingClientRect()
      if (!r.width || !r.height || (r.bottom <= innerHeight + 1 && r.right <= innerWidth + 1)) continue
      // Decoration may be cut: nobody misses the rest of a blurred picture.
      if (el.closest('[aria-hidden="true"]')) continue
      let inScroller = false
      for (let p = el.parentElement; p && p !== document.body; p = p.parentElement) if (scrolls(p)) inScroller = true
      const classes = (el.getAttribute('class') ?? '').split(' ').slice(0, 4).join('.')
      if (!inScroller) found.push(`${el.tagName.toLowerCase()}.${classes} (${Math.round(r.bottom)}/${innerHeight})`)
    }
    return found
  })
}

/** Resource id of settings.json in plugin-store (loaded by the app). */
async function storeRid() {
  return invoke<number>('plugin:store|get_store', { path: 'settings.json' })
}
