import { relaunch } from '@tauri-apps/plugin-process'
import { check, type Update } from '@tauri-apps/plugin-updater'
import { saveWindowState, StateFlags } from '@tauri-apps/plugin-window-state'
import { ref, shallowRef } from 'vue'
import { useSettingsStore } from '@/stores/settings'

export type UpdaterState = 'idle' | 'checking' | 'none' | 'available' | 'downloading' | 'error'

/** Checks the release endpoint (tauri.conf.json), downloads, installs, relaunches. */
export function useAppUpdater() {
  const state = ref<UpdaterState>('idle')
  const update = shallowRef<Update | null>(null)
  const progress = ref(0)
  const error = ref<string | null>(null)

  async function checkForUpdate() {
    state.value = 'checking'
    error.value = null
    try {
      await update.value?.close() // release the previous Update resource
      update.value = await check()
      state.value = update.value ? 'available' : 'none'
    } catch (e) {
      error.value = String(e)
      state.value = 'error'
    }
  }

  async function installAndRelaunch() {
    const pending = update.value
    if (!pending) return
    state.value = 'downloading'
    progress.value = 0
    let total = 0
    let received = 0
    try {
      await pending.download((event) => {
        if (event.event === 'Started') total = event.data.contentLength ?? 0
        if (event.event === 'Progress') {
          received += event.data.chunkLength
          progress.value = total > 0 ? received / total : 0
        }
      })
      // On Windows install() runs the installer and exits the process right away, without the
      // usual exit hooks - persist window geometry and settings first.
      await saveWindowState(StateFlags.ALL)
      await useSettingsStore().flush()
      await pending.install()
      await relaunch()
    } catch (e) {
      error.value = String(e)
      state.value = 'error'
    }
  }

  return { state, update, progress, error, checkForUpdate, installAndRelaunch }
}
