import { ref } from 'vue'
import { useErrorToast } from '@/composables/useErrorToast'
import { copyText } from '@/lib/clipboard'

/** Copies a text; `copied` is true for a moment, so that the button can say so. */
export function useCopy() {
  const showError = useErrorToast()
  const copied = ref(false)
  let timer: ReturnType<typeof setTimeout> | undefined

  async function copy(text: string) {
    try {
      await copyText(text)
    } catch (error) {
      showError(error)
      return
    }
    copied.value = true
    clearTimeout(timer)
    timer = setTimeout(() => (copied.value = false), 2000)
  }

  return { copied, copy }
}
