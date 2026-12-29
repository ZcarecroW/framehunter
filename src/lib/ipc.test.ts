import { mockIPC } from '@tauri-apps/api/mocks'
import { describe, expect, it } from 'vitest'
import type { AppInfo } from '@/bindings/AppInfo'
import { api, IpcError, toIpcError } from './ipc'

const info: AppInfo = { name: 'FrameHunter', version: '0.1.0', dataFolder: 'C:\\data' }

describe('ipc', () => {
  it('returns typed command results', async () => {
    mockIPC((cmd) => (cmd === 'app_info' ? info : undefined))
    await expect(api.appInfo()).resolves.toEqual(info)
  })

  it('maps serialized Rust errors to IpcError with kind and path', async () => {
    mockIPC(() => {
      throw { kind: 'blocked', message: 'Windows does not allow writing to x', path: 'C:\\x' }
    })
    const error = await api.backUpSaves().catch((e: unknown) => e)
    expect(error).toBeInstanceOf(IpcError)
    expect(error).toMatchObject({ kind: 'blocked', path: 'C:\\x' })
    expect(toIpcError('something')).toMatchObject({ kind: 'unknown', message: 'something', path: null })
  })

  it('passes camelCase arguments to Rust', async () => {
    let received: Record<string, unknown> | undefined
    mockIPC((_cmd, args) => {
      received = args as Record<string, unknown>
    })
    await api.loadMod('blimgui', () => {})
    expect(received).toHaveProperty('id', 'blimgui')
    expect(received).toHaveProperty('progress')
  })
})
