import UApp from '@nuxt/ui/components/App.vue'
import ui from '@nuxt/ui/vue-plugin'
import { mockIPC } from '@tauri-apps/api/mocks'
import { flushPromises, mount } from '@vue/test-utils'
import { describe, expect, it, vi } from 'vitest'
import { defineComponent, h } from 'vue'
import { i18n } from '@/i18n'
import { router } from '@/router'
import HomePage from './HomePage.vue'

// Nuxt UI overlays (toasts, tooltips) need the UApp wrapper.
const Host = defineComponent(() => () => h(UApp, null, { default: () => h(HomePage) }))

describe('HomePage', () => {
  it('shows the system info returned by Rust', async () => {
    mockIPC((cmd) =>
      cmd === 'app_info'
        ? { name: 'fabula-starter', version: '1.2.3', tauriVersion: '2.13.0', os: 'linux', arch: 'aarch64', debug: false }
        : undefined,
    )
    const wrapper = mount(Host, { global: { plugins: [ui, i18n, router] } })
    await flushPromises()
    expect(wrapper.text()).toContain('fabula-starter 1.2.3')
    expect(wrapper.text()).toContain('linux / aarch64')
  })

  it('shows a failed command as a translated toast with the Rust message as detail', async () => {
    mockIPC((cmd) => {
      if (cmd === 'app_info') throw { kind: 'io', message: 'disk unplugged' }
    })
    i18n.global.locale.value = 'de'
    const wrapper = mount(Host, { global: { plugins: [ui, i18n, router] } })
    await flushPromises()
    await vi.waitFor(() => expect(document.body.textContent).toContain('Datei- oder Gerätefehler'))
    expect(document.body.textContent).toContain('disk unplugged')
    wrapper.unmount()
  })
})
