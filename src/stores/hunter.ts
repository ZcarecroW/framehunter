import { defineStore } from 'pinia'
import { computed, ref, shallowRef } from 'vue'
import type { Catalogue } from '@/bindings/Catalogue'
import type { Choice } from '@/bindings/Choice'
import type { Entry } from '@/bindings/Entry'
import type { GameInfo } from '@/bindings/GameInfo'
import type { PlayState } from '@/bindings/PlayState'
import type { Settings } from '@/bindings/Settings'
import type { Tweak } from '@/bindings/Tweak'
import type { UpdateState } from '@/bindings/UpdateState'
import { api, IpcError } from '@/lib/ipc'

/** What several pages need: the game, the list of optimizations and their state. Rust owns all of it. */
export const useHunterStore = defineStore('hunter', () => {
  const catalogue = shallowRef<Catalogue | null>(null)
  const game = ref<GameInfo | null>(null)
  /** Looked for and not found. */
  const missing = ref(false)
  const entries = shallowRef<Entry[] | null>(null)
  const settings = ref<Settings | null>(null)
  const play = ref<PlayState | null>(null)
  const update = ref<UpdateState | null>(null)

  const running = computed(() => game.value?.running ?? false)
  /** Nothing can be changed now: the game runs, or its store is working on it. */
  const locked = computed(() => running.value || (game.value?.busy ?? false) || play.value?.phase != null)
  const tweaks = computed(() => new Map(catalogue.value?.tweaks.map((tweak) => [tweak.id, tweak])))
  const onCount = computed(() => entries.value?.filter((entry) => entry.state !== null).length ?? 0)

  const tweak = (id: string): Tweak | undefined => tweaks.value.get(id)
  const entry = (id: string): Entry | undefined => entries.value?.find((one) => one.tweak === id)

  async function refreshGame() {
    try {
      game.value = await api.gameInfo()
      missing.value = false
    } catch (error) {
      if (!(error instanceof IpcError && error.kind === 'gameMissing')) throw error
      game.value = null
      missing.value = true
    }
  }

  async function refreshEntries() {
    if (missing.value) return
    entries.value = await api.switches()
  }

  /** Once at the start and again when the window comes back. */
  async function load() {
    ;[catalogue.value, settings.value, play.value, update.value] = await Promise.all([
      api.catalogue(),
      api.settings(),
      api.playState(),
      api.updateState(),
    ])
    await refreshGame()
  }

  async function pickGame(folder: string) {
    game.value = await api.pickGame(folder)
    missing.value = false
    entries.value = null
    await refreshEntries()
  }

  async function change(on: Choice[], off: string[]) {
    try {
      return await api.change(on, off)
    } finally {
      await refreshEntries()
    }
  }

  async function saveSettings(change: Partial<Settings>) {
    if (!settings.value) return
    const before = settings.value
    settings.value = { ...before, ...change }
    try {
      await api.setSettings(settings.value)
    } catch (error) {
      settings.value = before
      throw error
    }
  }

  return {
    catalogue,
    game,
    missing,
    entries,
    settings,
    play,
    update,
    running,
    locked,
    onCount,
    tweak,
    entry,
    load,
    refreshGame,
    refreshEntries,
    pickGame,
    change,
    saveSettings,
  }
})
