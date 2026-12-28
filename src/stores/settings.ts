import { isTauri } from '@tauri-apps/api/core'
import { LazyStore } from '@tauri-apps/plugin-store'
import { defineStore } from 'pinia'
import { ref, watch } from 'vue'
import { applyLocale, type LocaleSetting } from '@/i18n'

/** Persisted user settings (settings.json in the app data dir, via plugin-store). */
export const useSettingsStore = defineStore('settings', () => {
  const locale = ref<LocaleSetting>('system')
  /** Webview zoom factor (useZoom). */
  const zoom = ref(1)
  /** The first-start dialog (WelcomeDialog) was completed. */
  const welcomeDone = ref(false)
  const disk = isTauri() ? new LazyStore('settings.json', { defaults: {}, autoSave: 200 }) : null

  async function load() {
    locale.value = (await disk?.get<LocaleSetting>('locale')) ?? 'system'
    zoom.value = (await disk?.get<number>('zoom')) ?? 1
    welcomeDone.value = (await disk?.get<boolean>('welcomeDone')) ?? false
    await applyLocale(locale.value)
  }

  watch(locale, async (value) => {
    await applyLocale(value)
    await disk?.set('locale', value)
  })
  watch(zoom, (value) => disk?.set('zoom', value))
  watch(welcomeDone, (value) => disk?.set('welcomeDone', value))

  /** Write pending changes now (autoSave is debounced) - e.g. before an update restarts the app. */
  async function flush() {
    await disk?.save()
  }

  return { locale, zoom, welcomeDone, load, flush }
})
