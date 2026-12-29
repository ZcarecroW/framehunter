import UApp from '@nuxt/ui/components/App.vue'
import ui from '@nuxt/ui/vue-plugin'
import { mockIPC } from '@tauri-apps/api/mocks'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { type Component, defineComponent, h } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import { i18n } from '@/i18n'

/** Mounts a component like the app does, in English. Overlays need the `UApp` around it. `prepare`: fills the store first. */
export function mountInApp(component: Component, props: Record<string, unknown> = {}, prepare?: () => void) {
  i18n.global.locale.value = 'en'
  const pinia = createPinia()
  setActivePinia(pinia)
  prepare?.()
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/:all(.*)*', component: { render: () => null } }] })
  const Host = defineComponent(() => () => h(UApp, null, { default: () => h(component, props) }))
  return mount(Host, { global: { plugins: [ui, i18n, pinia, router] }, attachTo: document.body })
}

export interface Call {
  command: string
  args: Record<string, unknown>
}

/** Answers the commands of Rust. Returns the list of calls; an unknown command fails the test. */
export function mockCommands(answers: Record<string, (args: Record<string, unknown>) => unknown>): Call[] {
  const calls: Call[] = []
  mockIPC((command, args) => {
    const given = (args ?? {}) as Record<string, unknown>
    calls.push({ command, args: given })
    const answer = answers[command]
    if (!answer) throw new Error(`no answer for ${command}`)
    return answer(given)
  })
  return calls
}

export const byTestId = <T extends HTMLElement = HTMLElement>(id: string) => document.querySelector<T>(`[data-testid="${id}"]`)
