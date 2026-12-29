import { flushPromises } from '@vue/test-utils'
import { afterEach, describe, expect, it } from 'vitest'
import type { Leftovers } from '@/bindings/Leftovers'
import type { LineVerdict } from '@/bindings/LineVerdict'
import { byTestId, mockCommands, mountInApp } from '@/test/mount'
import LeftoversPart from './LeftoversPart.vue'

const line = (name: string, verdict: LineVerdict, number: number) => ({ file: 'engine' as const, line: number, section: 'SystemSettings', name, value: '1', verdict })
const found: Leftovers = { lines: [line('r.No', 'unknown', 1), line('r.Menu', 'overruled', 2), line('r.Works', 'works', 3)], cleanings: [{ id: 1_700_000_000, lines: 5 }] }

afterEach(() => (document.body.innerHTML = ''))

describe('LeftoversPart', () => {
  it('takes out what does nothing and keeps what can work', async () => {
    const calls = mockCommands({ leftovers: () => found, clean_lines: () => null })
    const page = mountInApp(LeftoversPart)
    await flushPromises()
    expect(byTestId('leftovers-remove')!.textContent).toContain('Remove 2 entries')
    byTestId('leftovers-remove')!.click()
    await flushPromises()
    const lines = calls.find((call) => call.command === 'clean_lines')!.args.lines as Record<string, unknown>[]
    expect(lines.map((one) => one.name)).toEqual(['r.No', 'r.Menu'])
    // Rust compares the lines with the files: exactly its own fields
    expect(Object.keys(lines[0]!).sort()).toEqual(['file', 'line', 'name', 'section', 'value'])
    page.unmount()
  })

  it('shows the lines as they stand in the file, and puts earlier ones back', async () => {
    const calls = mockCommands({ leftovers: () => found, undo_cleaning: () => null })
    const page = mountInApp(LeftoversPart)
    await flushPromises()
    byTestId('leftovers-unknown')!.querySelector<HTMLButtonElement>('button[aria-expanded]')!.click()
    await flushPromises()
    expect(byTestId('leftovers-unknown')!.textContent).toContain('Engine.ini [SystemSettings] r.No=1')
    byTestId('leftovers-back')!.click()
    await flushPromises()
    expect(calls.find((call) => call.command === 'undo_cleaning')?.args).toEqual({ id: 1_700_000_000 })
    page.unmount()
  })

  it('says so when there is nothing foreign', async () => {
    mockCommands({ leftovers: () => ({ lines: [], cleanings: [] }) })
    const page = mountInApp(LeftoversPart)
    await flushPromises()
    expect(document.body.textContent).toContain('There is nothing foreign')
    expect(byTestId('leftovers-remove')).toBeNull()
    page.unmount()
  })
})
