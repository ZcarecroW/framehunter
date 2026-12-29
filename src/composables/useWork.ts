import { ref } from 'vue'
import { useErrorToast } from '@/composables/useErrorToast'

/** Runs one command at a time, says while it runs, and explains a failure. Returns `undefined` after a failure. */
export function useWork() {
  const showError = useErrorToast()
  /** Name of what runs right now, `null` = nothing. */
  const busy = ref<string | null>(null)

  async function run<T>(name: string, job: () => Promise<T>): Promise<T | undefined> {
    if (busy.value !== null) return undefined
    busy.value = name
    try {
      return await job()
    } catch (error) {
      showError(error)
      return undefined
    } finally {
      busy.value = null
    }
  }

  return { busy, run }
}
