import { flushPromises } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'
import type { Space } from '@/bindings/Space'
import { byTestId, mockCommands, mountInApp } from '@/test/mount'
import SpacePart from './SpacePart.vue'

const confirm = vi.hoisted(() => vi.fn())
vi.mock('@/composables/useConfirm', () => ({ useConfirm: () => confirm }))

const GB = 1024 ** 3
const voice = (id: string, tag: string, keep: 'always' | 'store' | 'windows' | null, there = 8 * GB) => ({ id, tag, keep, room: { there, gone: 8 * GB - there } })
const space: Space = {
  used: 189 * GB,
  free: 90 * GB,
  possible: true,
  oldCopies: { there: 67 * GB, gone: 0 },
  voices: [voice('English(US)', 'en', 'always'), voice('German', 'de', 'windows'), voice('Italian', 'it', null), voice('Korean', 'ko', null, 0)],
}
const box = (id: string) => document.querySelector<HTMLButtonElement>(`[data-testid="${id}"] [role="checkbox"]`) ?? byTestId<HTMLButtonElement>(id)
const ticked = () => ['voice-en', 'voice-de', 'voice-it', 'voice-ko'].filter((id) => box(id)!.getAttribute('aria-checked') === 'true')

afterEach(() => {
  document.body.innerHTML = ''
  confirm.mockReset()
})

describe('SpacePart', () => {
  it('suggests old copies only: which voices somebody listens to nobody can know', async () => {
    mockCommands({ space: () => space })
    const page = mountInApp(SpacePart)
    await flushPromises()
    expect(ticked()).toEqual([])
    expect(document.body.textContent).toContain('67 GB chosen')
    // English is needed, Korean is gone already
    expect([box('voice-en')!.disabled, box('voice-de')!.disabled, box('voice-ko')!.disabled]).toEqual([true, false, true])
    page.unmount()
  })

  it('"choose all others" leaves the languages of the PC, and asks before it deletes', async () => {
    const calls = mockCommands({ space: () => space, empty_space: () => 75 * GB })
    const page = mountInApp(SpacePart)
    await flushPromises()
    ;[...document.querySelectorAll('button')].find((button) => button.textContent?.includes('Choose all others'))!.click()
    await flushPromises()
    expect(ticked()).toEqual(['voice-it'])

    confirm.mockResolvedValueOnce(false)
    byTestId('space-empty')!.click()
    await flushPromises()
    expect(confirm.mock.calls[0]![0].description).toContain('Italian')
    expect(calls.some((call) => call.command === 'empty_space')).toBe(false)

    confirm.mockResolvedValueOnce(true)
    byTestId('space-empty')!.click()
    await flushPromises()
    expect(calls.find((call) => call.command === 'empty_space')?.args).toEqual({ wish: { oldCopies: true, voices: ['Italian'] } })
    expect(byTestId('space-done')!.textContent).toContain('75 GB')
    page.unmount()
  })
})
