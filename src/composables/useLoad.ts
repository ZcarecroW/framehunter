import { ref } from 'vue'
import { useErrorToast } from '@/composables/useErrorToast'

/**
 * Loads something that can change while it is being loaded. A call during a load is not lost: it loads once more, and
 * only the newest answer counts.
 */
export function useLoad<T>(job: () => Promise<T>, done: (value: T) => void) {
  const showError = useErrorToast()
  const loading = ref(false)
  let again = false

  async function load() {
    again = true
    if (loading.value) return
    loading.value = true
    try {
      while (again) {
        again = false
        const value = await job()
        if (!again) done(value)
      }
    } catch (error) {
      showError(error)
    } finally {
      loading.value = false
    }
  }

  return { loading, load }
}
