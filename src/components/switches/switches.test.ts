import { flushPromises } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { Advice } from '@/bindings/Advice'
import type { Catalogue } from '@/bindings/Catalogue'
import type { Choice } from '@/bindings/Choice'
import type { Entry } from '@/bindings/Entry'
import type { Goal } from '@/bindings/Goal'
import type { PlannedStep } from '@/bindings/PlannedStep'
import type { Settings } from '@/bindings/Settings'
import type { Tweak } from '@/bindings/Tweak'
import type { Variant } from '@/bindings/Variant'
import { useHunterStore } from '@/stores/hunter'
import { byTestId, mockCommands, mountInApp } from '@/test/mount'
import AutopilotView from './AutopilotView.vue'
import TweakRow from './TweakRow.vue'

const words = (en: string) => ({ de: `${en} (de)`, en })
const variant = (id: string, gain: number, menu?: string): Variant => ({
  id, name: null, gain, percent: null, visible: 1, when: [], input: null,
  steps: [{ engine: menu ? null : 'r.X', setting: null, profile: null, menu: menu ?? null, system: null, input: null, to: menu ? id : '1' } as unknown as Variant['steps'][number]],
})
const tweak = (id: string, variants: Variant[]): Tweak => ({
  id, area: 'light', outside: false, evidence: 'measured', sources: [], needs: [], excludes: [], name: words(id), menuName: null,
  short: words(`${id} short`), notice: words('n'), caution: null, variants, goals: {},
} as unknown as Tweak)
const entry = (id: string, more: Partial<Entry> = {}): Entry => ({ tweak: id, state: null, chosen: null, now: null, hurdle: null, ...more })
const choice = (id: string, one = 'on'): Choice => ({ tweak: id, variant: one, value: null })

const single = tweak('critters', [variant('on', 2)])
const levels = tweak('fog', [variant('High', 1, 'Fog'), variant('Low', 3, 'Fog')])
const catalogue = { tweaks: [single, levels], myths: [], guides: [], sources: {} } as unknown as Catalogue
const outcome = (steps: PlannedStep[] = []) => ({ steps, files: [] })

afterEach(() => (document.body.innerHTML = ''))

describe('TweakRow', () => {
  const row = (one: Tweak, state: Entry, answers = {}) => {
    const calls = mockCommands({ change: () => outcome(), switches: () => [state], ...answers })
    const page = mountInApp(TweakRow, { tweak: one, entry: state }, () => (useHunterStore().catalogue = catalogue))
    return { calls, page, control: () => byTestId<HTMLButtonElement>(`switch-${one.id}`)! }
  }

  it('switches on and off without opening the row', async () => {
    const { calls, page, control } = row(single, entry('critters'))
    control().click()
    await flushPromises()
    expect(calls[0]).toEqual({ command: 'change', args: { on: [choice('critters')], off: [] } })
    expect(byTestId('row-critters')!.getAttribute('aria-expanded')).toBe('false')
    page.unmount()

    const on = row(single, entry('critters', { state: 'on', chosen: choice('critters') }))
    on.control().click()
    await flushPromises()
    expect(on.calls[0]?.args).toEqual({ on: [], off: ['critters'] })
    on.page.unmount()
  })

  it('a switch that no longer fits the game can be switched off, but not on', async () => {
    const paused = { hurdle: { kind: 'paused', name: { kind: 'missing', name: 'r.X' } } } as unknown as Partial<Entry>
    const off = row(single, entry('critters', paused))
    expect(off.control().disabled).toBe(true)
    off.page.unmount()
    const on = row(single, entry('critters', { state: 'on', chosen: choice('critters'), ...paused }))
    expect(on.control().disabled).toBe(false)
    on.page.unmount()
  })
})

describe('AutopilotView', () => {
  const settings = { goal: 'smooth' } as Settings
  const advice = (goal: Goal, ids: [string, boolean][]): Advice => ({
    goal, already: [], hurdles: {},
    proposals: ids.map(([id, solid]) => ({ choice: choice(id, id === 'fog' ? 'Low' : 'on'), solid, now: null })),
  })
  const view = (answers: Parameters<typeof mockCommands>[0]) => {
    const calls = mockCommands({ set_settings: () => null, switches: () => [entry('critters'), entry('fog')], ...answers })
    const page = mountInApp(AutopilotView, {}, () => {
      const store = useHunterStore()
      store.catalogue = catalogue
      store.settings = settings
      store.entries = [entry('critters'), entry('fog')]
    })
    return { calls, page }
  }
  // oxlint-disable-next-line unicorn/no-thenable -- a field of PlannedStep, never a function
  const step = (id: string): PlannedStep => ({ switch: id, target: { kind: 'graphics', option: 'Fog' }, now: null, then: 'Low', kind: 'change' })

  it('ticks what is proven, shows the plan, and changes nothing before the yes', async () => {
    const { calls, page } = view({
      advise: () => advice('smooth', [['fog', true], ['critters', false]]),
      preview: () => outcome([step('fog')]),
      change: () => outcome([step('fog')]),
    })
    await flushPromises()
    const box = (id: string) => byTestId(`proposal-${id}`)!.querySelector('[role="checkbox"]')!.getAttribute('aria-checked')
    expect([box('fog'), box('critters')]).toEqual(['true', 'false'])
    byTestId('autopilot-apply')!.click()
    await vi.waitFor(() => expect(byTestId('plan')).not.toBeNull())
    // Values of the menu read like in the game
    expect(byTestId('plan')!.textContent).toContain('Low')
    expect(calls.some((call) => call.command === 'change')).toBe(false)
    byTestId('plan-confirm')!.click()
    await vi.waitFor(() => expect(byTestId('autopilot-done')).not.toBeNull())
    expect(calls.find((call) => call.command === 'change')?.args).toEqual({ on: [choice('fog', 'Low')], off: [] })
    page.unmount()
  })

  it('looks again after the change, and shows nothing that is on already', async () => {
    let applied = false
    const { page } = view({
      advise: () => advice('smooth', applied ? [] : [['fog', true]]),
      preview: () => outcome([step('fog')]),
      change: () => ((applied = true), outcome([step('fog')])),
    })
    await flushPromises()
    byTestId('autopilot-apply')!.click()
    await vi.waitFor(() => expect(byTestId('plan-confirm')).not.toBeNull())
    byTestId('plan-confirm')!.click()
    await vi.waitFor(() => expect(byTestId('proposal-fog')).toBeNull())
    page.unmount()
  })

  it('shows the suggestions for the goal that was chosen last, however quick the clicks', async () => {
    const waiting: (() => void)[] = []
    const { page } = view({
      advise: ({ goal }) => new Promise((resolve) => waiting.push(() => resolve(advice(goal as Goal, [[goal === 'looks' ? 'critters' : 'fog', true]])))),
    })
    await flushPromises()
    byTestId<HTMLInputElement>('goal-fps')!.click()
    byTestId<HTMLInputElement>('goal-looks')!.click()
    await flushPromises()
    waiting.shift()!()
    await flushPromises()
    expect(byTestId('proposal-fog')).toBeNull()
    waiting.shift()!()
    await flushPromises()
    expect([waiting.length, byTestId('proposal-critters') !== null, byTestId('proposal-fog')]).toEqual([0, true, null])
    page.unmount()
  })
})
