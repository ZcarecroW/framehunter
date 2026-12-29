import { flushPromises } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'
import { useLoad } from './useLoad'

const showError = vi.hoisted(() => vi.fn())
vi.mock('@/composables/useErrorToast', () => ({ useErrorToast: () => showError }))

describe('useLoad', () => {
  it('loads once more when something changes during a load, and drops the old answer', async () => {
    const answers: ((value: string) => void)[] = []
    const got: string[] = []
    const { load, loading } = useLoad(
      () => new Promise<string>((resolve) => answers.push(resolve)),
      (value) => got.push(value),
    )
    void load()
    void load()
    void load()
    expect([answers.length, loading.value]).toEqual([1, true])
    answers[0]!('old')
    await flushPromises()
    expect([answers.length, got]).toEqual([2, []])
    answers[1]!('new')
    await flushPromises()
    expect([answers.length, got, loading.value]).toEqual([2, ['new'], false])
  })

  it('explains a failure and can load again', async () => {
    const got: number[] = []
    let fails = true
    const { load, loading } = useLoad(
      async () => {
        if (fails) throw new Error('no')
        return 1
      },
      (value) => got.push(value),
    )
    await load()
    expect(showError).toHaveBeenCalledOnce()
    expect(loading.value).toBe(false)
    fails = false
    await load()
    expect(got).toEqual([1])
  })
})
