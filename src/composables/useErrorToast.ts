import { useI18n } from 'vue-i18n'
import type { AppErrorKind } from '@/bindings/AppErrorKind'
import { IpcError } from '@/lib/ipc'

/**
 * Shows a failed command as a toast. Rust messages are English (they come from `AppError`'s
 * `Display`), so the title is translated per error kind and the Rust text is only the detail.
 * A new `AppErrorKind` in Rust makes this map fail to type-check until it gets a title.
 */
export function useErrorToast() {
  const { t } = useI18n()
  const toast = useToast()
  const titles: Record<AppErrorKind | 'unknown', () => string> = {
    io: () => t('errors.io'),
    tauri: () => t('errors.tauri'),
    invalidInput: () => t('errors.invalidInput'),
    unknown: () => t('errors.unknown'),
  }
  return (error: unknown) => {
    const kind = error instanceof IpcError ? error.kind : 'unknown'
    toast.add({
      title: titles[kind](),
      description: error instanceof IpcError ? error.message : String(error),
      color: 'error',
      icon: 'nucleo:circle-xmark',
    })
  }
}
