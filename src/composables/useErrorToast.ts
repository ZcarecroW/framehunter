import { useI18n } from 'vue-i18n'
import type { AppErrorKind } from '@/bindings/AppErrorKind'
import { toIpcError } from '@/lib/ipc'

/** Kinds whose own sentence says everything; the English detail from Rust would only confuse. */
const CLEAR: ReadonlySet<string> = new Set<AppErrorKind>([
  'gameRunning',
  'gameBusy',
  'gameMissing',
  'startGameFirst',
  'didNotStart',
  'needsSdk',
  'declined',
  'offline',
])

/**
 * Explains a failed command in the user's language: what happened, and what helps. Rust messages are English, so they
 * are only the detail. A new `AppErrorKind` in Rust makes this map fail to type-check until it gets its texts.
 */
export function useErrorText() {
  const { t } = useI18n()
  const texts: Record<AppErrorKind | 'unknown', () => [title: string, help: string]> = {
    io: () => [t('errors.io.title'), t('errors.io.help')],
    tauri: () => [t('errors.tauri.title'), t('errors.tauri.help')],
    invalidInput: () => [t('errors.invalidInput.title'), t('errors.invalidInput.help')],
    gameRunning: () => [t('errors.gameRunning.title'), t('errors.gameRunning.help')],
    gameBusy: () => [t('errors.gameBusy.title'), t('errors.gameBusy.help')],
    gameMissing: () => [t('errors.gameMissing.title'), t('errors.gameMissing.help')],
    startGameFirst: () => [t('errors.startGameFirst.title'), t('errors.startGameFirst.help')],
    didNotStart: () => [t('errors.didNotStart.title'), t('errors.didNotStart.help')],
    blocked: () => [t('errors.blocked.title'), t('errors.blocked.help')],
    damaged: () => [t('errors.damaged.title'), t('errors.damaged.help')],
    foreign: () => [t('errors.foreign.title'), t('errors.foreign.help')],
    needsSdk: () => [t('errors.needsSdk.title'), t('errors.needsSdk.help')],
    notAllowed: () => [t('errors.notAllowed.title'), t('errors.notAllowed.help')],
    declined: () => [t('errors.declined.title'), t('errors.declined.help')],
    offline: () => [t('errors.offline.title'), t('errors.offline.help')],
    server: () => [t('errors.server.title'), t('errors.server.help')],
    gameFiles: () => [t('errors.gameFiles.title'), t('errors.gameFiles.help')],
    update: () => [t('errors.update.title'), t('errors.update.help')],
    unknown: () => [t('errors.unknown.title'), t('errors.unknown.help')],
  }
  return (raw: unknown) => {
    const error = toIpcError(raw)
    const [title, help] = texts[error.kind]()
    const detail = CLEAR.has(error.kind) ? null : (error.path ?? error.message)
    return { title, help, detail, kind: error.kind }
  }
}

/** Shows a failed command as a toast. */
export function useErrorToast() {
  const toast = useToast()
  const explain = useErrorText()
  return (error: unknown) => {
    const { title, help, detail } = explain(error)
    toast.add({
      title,
      description: detail ? `${help}\n${detail}` : help,
      color: 'error',
      icon: 'nucleo:circle-xmark',
      ui: { description: 'whitespace-pre-line wrap-anywhere' },
    })
  }
}
