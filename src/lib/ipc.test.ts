import { mockIPC } from '@tauri-apps/api/mocks'
import { describe, expect, it } from 'vitest'
import type { AppInfo } from '@/bindings/AppInfo'
import { api, IpcError } from './ipc'

const info: AppInfo = {
  name: 'fabula-starter',
  version: '0.1.0',
  tauriVersion: '2.13.0',
  os: 'windows',
  arch: 'x86_64',
  debug: true,
}

describe('ipc', () => {
  it('returns typed command results', async () => {
    mockIPC((cmd) => (cmd === 'app_info' ? info : undefined))
    await expect(api.appInfo()).resolves.toEqual(info)
  })

  it('maps serialized Rust errors to IpcError with kind', async () => {
    mockIPC(() => {
      throw { kind: 'invalidInput', message: 'steps must be between 1 and 1000' }
    })
    const error = await api.runDemoJob(0, () => {}).catch((e: unknown) => e)
    expect(error).toBeInstanceOf(IpcError)
    expect(error).toMatchObject({ kind: 'invalidInput', message: 'steps must be between 1 and 1000' })
  })

  it('passes camelCase arguments to Rust', async () => {
    let received: Record<string, unknown> | undefined
    mockIPC((_cmd, args) => {
      received = args as Record<string, unknown>
    })
    await api.runDemoJob(3, () => {})
    expect(received).toHaveProperty('steps', 3)
    expect(received).toHaveProperty('onEvent')
  })
})
