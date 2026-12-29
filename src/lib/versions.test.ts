import { describe, expect, it } from 'vitest'
import { isNewer } from './versions'

describe('isNewer', () => {
  it('compares numbers, not letters', () => {
    const cases: [string, string, boolean][] = [
      ['1.9', '1.10', true],
      ['1.10', '1.9', false],
      ['1.2', '1.2.0', false],
      ['1.2', '1.2.1', true],
      ['v2', '2.1', true],
      ['beta', '1.0', false],
      ['1.0', '', false],
    ]
    for (const [have, offered, newer] of cases) expect([have, offered, isNewer(have, offered)]).toEqual([have, offered, newer])
  })
})
