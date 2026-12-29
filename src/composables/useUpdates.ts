import { computed, ref } from 'vue'
import type { Progress } from '@/bindings/Progress'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'

const checking = ref(false)
const progress = ref<Progress | null>(null)

/** One state for the whole app: the check can start from the settings, the tray or by itself. */
export function useUpdates() {
  const store = useHunterStore()

  async function check() {
    if (checking.value) return
    checking.value = true
    try {
      store.update = await api.checkUpdates()
    } finally {
      checking.value = false
    }
  }

  /** Windows closes the app at the end and starts the new version. */
  async function install() {
    progress.value = { done: 0, total: null }
    try {
      await api.installUpdate((next) => (progress.value = next))
    } finally {
      progress.value = null
    }
  }

  const percent = computed(() => (progress.value?.total ? (progress.value.done / progress.value.total) * 100 : null))
  return { checking, installing: computed(() => progress.value !== null), percent, check, install }
}
