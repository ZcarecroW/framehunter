// The main ways through the app, checked where it counts: in the files of the (fake) game.
import { $, $$, browser, expect } from '@wdio/globals'
import { drop, file, go, inWorld, passWelcome } from '../app.ts'
import de from '../../src/locales/de.json' with { type: 'json' }
import en from '../../src/locales/en.json' with { type: 'json' }

const CONFIG = ['Saved', 'Config', 'Windows']
const menu = () => file(...CONFIG, 'GameUserSettings.ini')
const engine = () => file(...CONFIG, 'Engine.ini')
const PAK = ['Game', 'OakGame', 'Content', 'Paks', 'Less Fog-268-1-2-1760000000_99_P.pak']

async function confirm() {
  await $('[data-testid="confirm-ok"]').waitForDisplayed()
  await $('[data-testid="confirm-ok"]').click()
}

describe('FrameHunter', () => {
  let original: string | null
  let originalEngine: string | null
  before(async () => {
    await passWelcome()
    original = menu()
    originalEngine = engine()
  })

  it('shows the plan of the autopilot, writes it, and takes back everything byte for byte', async () => {
    await go('/switches', 'autopilot')
    await $('[data-testid="proposal-lighting"]').waitForDisplayed()
    // An experiment is offered but never ticked
    await $('[data-testid="goal-fps"]').parentElement().click()
    const experiment = $('[data-testid="proposal-coarser-shapes"] [role="checkbox"]')
    await experiment.waitForExist()
    expect(await experiment.getAttribute('aria-checked')).toBe('false')
    await $('[data-testid="autopilot-apply"]').click()
    await $('[data-testid="plan"]').waitForDisplayed()
    expect(menu()).toBe(original)
    expect(engine()).toBe(originalEngine)
    await $('[data-testid="plan-confirm"]').click()
    await $('[data-testid="autopilot-done"]').waitForDisplayed()
    expect(menu()).toContain('("Lumen", "Low")')
    expect(engine()).toContain('gbx.Critters.Enabled=0')
    expect(engine()).not.toContain('MaxPixelsPerEdge')

    await go('/history', 'history-page')
    await $('[data-testid="reset-all"]').click()
    await confirm()
    await $('[data-testid="reset-result"]').waitForDisplayed()
    expect(menu()).toBe(original)
    expect(engine()).toBe(originalEngine)
  })

  it('switches a single optimization on and off', async () => {
    await go('/switches?view=all', 'row-critters')
    const toggle = $('[data-testid="switch-critters"]')
    await toggle.scrollIntoView({ block: 'center' })
    await toggle.click()
    await browser.waitUntil(async () => engine()?.includes('gbx.Critters.Enabled=0'))
    await browser.waitUntil(async () => (await toggle.getAttribute('aria-checked')) === 'true')
    // The row did not open by that; its own button opens it
    expect(await $$('[data-testid="row-critters"][aria-expanded="true"]').length).toBe(0)
    await toggle.click()
    await browser.waitUntil(async () => engine() === originalEngine)
  })

  it('takes a dropped mod over, puts it into the game and takes it out again', async () => {
    await go('/mods', 'sdk-card')
    await drop([inWorld('Downloads', 'Less Fog-268-1-2-1760000000.pak')])
    await $('[data-testid="package"]').waitForDisplayed()
    await expect($('[data-testid="package"]')).toHaveText(expect.stringContaining('TimeOfDayCycle'))
    expect(file(...PAK)).toBe(null)
    await $('[data-testid="package-add"]').click()
    const toggle = $('[data-testid="mod-less-fog"] [role="switch"]')
    await toggle.waitForExist()
    await browser.waitUntil(async () => file(...PAK) !== null)
    await browser.waitUntil(async () => (await toggle.getAttribute('aria-checked')) === 'true')
    await toggle.click()
    await browser.waitUntil(async () => file(...PAK) === null)
  })

  it('takes out dead lines of a tweak package and puts them back', async () => {
    await go('/care?view=clean', 'leftovers-remove')
    // Two unknown names, one line the menu overrules, one value the game has anyway
    await expect($('[data-testid="leftovers-unknown"]')).toHaveText(expect.stringContaining('2'))
    await $('[data-testid="leftovers-remove"]').click()
    await browser.waitUntil(async () => !engine()?.includes('r.ParallelShaderCompile'))
    expect(engine()).toBe('; Ultimate Engine.ini\r\n[SystemSettings]\r\ngbx.Wind.Active=1\r\n')
    await $('[data-testid="leftovers-back"]').click()
    await browser.waitUntil(async () => engine() === originalEngine)
  })

  it('frees the room of old copies and leaves the data that is still needed', async () => {
    const container = ['Game', 'OakGame', 'Content', 'Paks', 'pakchunk0-Windows_0_P.ucas']
    const before = file(...container)!
    await go('/care?view=clean', 'space-old')
    await $('[data-testid="space-empty"]').click()
    await confirm()
    await $('[data-testid="space-done"]').waitForDisplayed()
    const after = file(...container)!
    const megabyte = 1 << 20
    expect([after.length, after.charCodeAt(megabyte)]).toEqual([before.length, 0])
    expect(after.slice(5 * megabyte) === before.slice(5 * megabyte)).toBe(true)
  })

  it('backs up the saves', async () => {
    await go('/care?view=saves', 'saves')
    const backups = () => $$('[data-testid="saves"] section:last-of-type li').length
    const had = await backups()
    await $('[data-testid="back-up"]').click()
    // Switching the mod on has made a copy already: then there is nothing new, and the app says so
    await browser.waitUntil(async () => (await backups()) >= Math.max(1, had))
  })

  it('never starts anything in a test', async () => {
    await go('/', 'home-page')
    await $('[data-testid="play"]').click()
    // The message of `Error::DidNotStart`, in the language of the PC
    const titles = [de, en].map((texts) => texts.errors.didNotStart.title)
    await browser.waitUntil(async () => {
      const page = await browser.execute(() => document.body.innerText)
      return titles.some((title) => page.includes(title))
    })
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
