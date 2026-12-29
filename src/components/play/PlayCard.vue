<script setup lang="ts">
import type { DropdownMenuItem } from '@nuxt/ui'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { PlayOptions } from '@/bindings/PlayOptions'
import { useErrorToast } from '@/composables/useErrorToast'
import { useWords } from '@/composables/useWords'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const { duration } = useWords()
const store = useHunterStore()
const showError = useErrorToast()
const { busy, run } = useWork()

const phase = computed(() => store.play?.phase ?? null)
const options = computed(() => store.settings?.play ?? null)

const title = computed(() => {
  if (phase.value) return t(`play.phase.${phase.value}`)
  if (store.running) return t('play.running')
  return store.game?.busy ? t('play.storeBusy') : t('play.ready')
})
/** What happens around the session, as one sentence. */
const around = computed(() => {
  if (!options.value) return ''
  const parts = [
    options.value.backUpSaves && t('play.does.backUp'),
    options.value.skipLogos && store.game?.store !== 'epic' && t('play.does.logos'),
    options.value.close.length > 0 && t('play.does.close', { n: options.value.close.length }, options.value.close.length),
    options.value.record && t('play.does.record'),
  ].filter((part) => typeof part === 'string')
  return parts.length ? parts.join(' · ') : t('play.does.nothing')
})

const set = (change: Partial<PlayOptions>) =>
  options.value && store.saveSettings({ play: { ...options.value, ...change } }).catch(showError)
const start = (withoutMods: boolean) => run('play', () => api.play(withoutMods))

const more = computed<DropdownMenuItem[]>(() => [
  { label: t('play.withoutMods'), icon: 'nucleo:puzzle-piece', onSelect: () => void start(true) },
])

// The clock of a running session. It only ticks then: a page that waits does nothing.
const played = ref<number | null>(null)
watch(
  () => phase.value === 'playing',
  (playing, _, onCleanup) => {
    played.value = null
    if (!playing) return
    const start = Date.now()
    const tick = () => (played.value = (Date.now() - start) / 1000)
    tick()
    const timer = setInterval(tick, 1000)
    onCleanup(() => clearInterval(timer))
  },
  { immediate: true },
)
const clock = computed(() => (played.value === null ? null : duration(played.value)))
</script>

<template>
  <section class="surface overflow-hidden" data-testid="play-card">
    <div class="flex flex-wrap items-center gap-6 p-6">
      <div class="min-w-0 flex-1 basis-64 space-y-1">
        <h2 class="text-2xl font-semibold tracking-tight text-highlighted">{{ t('play.title') }}</h2>
        <p class="flex items-center gap-2 text-sm text-toned" aria-live="polite">
          <span v-if="phase || store.running" class="size-2 shrink-0 rounded-full bg-(--ui-success)" aria-hidden="true" />
          {{ title }}<template v-if="clock"> · {{ clock }}</template>
        </p>
        <p v-if="store.game?.build" class="selectable text-xs text-muted">{{ t('game.versionLong', { build: store.game.build }) }}</p>
      </div>
      <div class="flex shrink-0 items-center gap-2">
        <UButton v-if="phase === 'starting'" color="neutral" variant="outline" @click="api.stopWaiting().catch(showError)">{{ t('play.stopWaiting') }}</UButton>
        <UFieldGroup v-else size="xl">
          <UButton icon="nucleo:media-play" class="px-6" :disabled="store.locked" :loading="busy === 'play' || phase !== null" data-testid="play" @click="start(false)">
            {{ t('play.button') }}
          </UButton>
          <UDropdownMenu :items="more" :content="{ align: 'end' }">
            <UButton icon="nucleo:chevron-down" :disabled="store.locked" :aria-label="t('play.more')" />
          </UDropdownMenu>
        </UFieldGroup>
      </div>
    </div>
    <div class="flex flex-wrap items-center justify-between gap-3 border-t border-default px-6 py-3 text-sm">
      <p class="min-w-0 flex-1 text-muted">{{ around }}</p>
      <UPopover v-if="options" :content="{ align: 'end' }">
        <UButton color="neutral" variant="ghost" size="sm" icon="nucleo:sliders-3">{{ t('play.adjust') }}</UButton>
        <template #content>
          <div class="w-96 space-y-4 p-4">
            <USwitch :model-value="options.backUpSaves" :label="t('play.options.backUp')" :description="t('play.options.backUpText')" @update:model-value="set({ backUpSaves: $event })" />
            <USwitch
              :model-value="options.skipLogos"
              :label="t('play.options.logos')"
              :description="t(store.game?.store === 'epic' ? 'play.options.logosEpic' : 'play.options.logosText')"
              :disabled="store.game?.store === 'epic'"
              @update:model-value="set({ skipLogos: $event })"
            />
            <USwitch :model-value="options.record" :label="t('play.options.record')" :description="t('play.options.recordText')" @update:model-value="set({ record: $event })" />
            <p class="text-xs text-muted">{{ t('play.options.more') }}</p>
          </div>
        </template>
      </UPopover>
    </div>
  </section>
</template>
