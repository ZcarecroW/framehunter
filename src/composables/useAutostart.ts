import { isTauri } from '@tauri-apps/api/core'
import { disable, enable, isEnabled } from '@tauri-apps/plugin-autostart'
import { ref } from 'vue'

/**
 * Start at login (tauri-plugin-autostart: Windows Run key, macOS LaunchAgent, Linux .desktop in
 * ~/.config/autostart). The OS holds the state - the Windows installer may have set it, the user
 * may have turned it off in Task Manager - so it is read, not stored in settings.json.
 */
export function useAutostart() {
  const enabled = ref(false)
  const available = isTauri()

  async function refresh() {
    if (available) enabled.value = await isEnabled()
  }

  async function set(value: boolean) {
    if (!available) return
    if (value) await enable()
    else await disable()
    await refresh()
  }

  return { enabled, available, refresh, set }
}
