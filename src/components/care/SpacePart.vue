<script setup lang="ts">
// What of the game's folder is never read, and giving that room back to the drive.
import { computed, onMounted, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Space } from '@/bindings/Space'
import type { Voice } from '@/bindings/Voice'
import ExternalLink from '@/components/ExternalLink.vue'
import { useConfirm } from '@/composables/useConfirm'
import { useWords } from '@/composables/useWords'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'

const { t, locale } = useI18n()
const { bytes } = useWords()
const store = useHunterStore()
const confirm = useConfirm()
const { busy, run } = useWork()

const space = shallowRef<Space | null>(null)
/** Never read by anybody, so it is suggested. Which voices the user listens to only the user knows: none is ticked. */
const oldCopies = ref(true)
const voices = ref(new Set<string>())
const won = ref<number | null>(null)
const load = async () => (space.value = (await run('load', api.space)) ?? space.value)
onMounted(load)

const names = computed(() => new Intl.DisplayNames([locale.value], { type: 'language' }))
const nameOf = (voice: Voice) => (voice.tag && names.value.of(voice.tag)) || voice.id
const sum = (list: Voice[], what: 'there' | 'gone' = 'there') => list.reduce((all, voice) => all + voice.room[what], 0)

const others = computed(() => (space.value?.voices ?? []).filter((voice) => !voice.keep))
const picked = computed(() => (space.value?.voices ?? []).filter((voice) => voices.value.has(voice.id) && voice.room.there > 0))
const spare = computed(() => (space.value ? space.value.oldCopies.there + sum(others.value) : 0))
const chosen = computed(() => (space.value ? (oldCopies.value ? space.value.oldCopies.there : 0) + sum(picked.value) : 0))
const gone = computed(() => (space.value ? space.value.oldCopies.gone + sum(space.value.voices, 'gone') : 0))
const parts = computed(() => {
  if (!space.value) return []
  return [
    { id: 'needed', size: space.value.used - spare.value, colour: 'bg-(--ui-text-dimmed)' },
    { id: 'voices', size: sum(others.value), colour: 'bg-(--ui-info)' },
    { id: 'old', size: space.value.oldCopies.there, colour: 'bg-primary' },
  ].filter((part) => part.size > 0)
})
const back = computed(() => {
  const size = bytes(gone.value)
  if (store.game?.store === 'steam') return t('space.backSteam', { size })
  return t(store.game?.store === 'epic' ? 'space.backEpic' : 'space.backOther', { size })
})

function toggle(id: string, on: boolean | 'indeterminate') {
  const next = new Set(voices.value)
  if (on === true) next.add(id)
  else next.delete(id)
  voices.value = next
}
const chooseOthers = () => (voices.value = new Set(others.value.filter((voice) => voice.room.there > 0).map((voice) => voice.id)))

async function empty() {
  const mute = picked.value.map(nameOf).join(', ')
  const yes = await confirm({
    title: t('space.confirmTitle', { size: bytes(chosen.value) }),
    description: [t('space.confirmText'), mute && t('space.confirmVoices', { names: mute })].filter(Boolean).join(' '),
    confirmLabel: t('space.empty'),
    danger: true,
  })
  if (!yes) return
  const wish = { oldCopies: oldCopies.value, voices: picked.value.map((voice) => voice.id) }
  won.value = (await run('empty', () => api.emptySpace(wish))) ?? null
  voices.value = new Set()
  await load()
}
</script>

<template>
  <section class="space-y-3" data-testid="space">
    <h2 class="heading">{{ t('space.title') }}</h2>
    <USkeleton v-if="!space && busy === 'load'" class="h-40 w-full" role="status" :aria-label="t('space.loading')" />

    <template v-if="space">
      <UAlert
        v-if="won !== null"
        color="success"
        variant="subtle"
        icon="nucleo:circle-check"
        :title="t('space.doneTitle', { size: bytes(won) })"
        :description="t('space.doneText')"
        data-testid="space-done"
      />
      <UAlert v-if="!space.possible" color="neutral" variant="subtle" icon="nucleo:circle-info" :description="t('space.notPossible')" />

      <div class="surface space-y-4 p-5">
        <div>
          <p class="text-2xl font-semibold text-highlighted">{{ t('space.used', { size: bytes(space.used) }) }}</p>
          <p class="text-sm text-muted">{{ spare > 0 ? t('space.spare', { size: bytes(spare) }) : t('space.nothingSpare') }} {{ t('space.free', { size: bytes(space.free) }) }}</p>
        </div>
        <div class="flex h-3 gap-0.5" aria-hidden="true">
          <span
            v-for="part in parts"
            :key="part.id"
            class="min-w-1 rounded-sm forced-colors:border forced-colors:border-[CanvasText]"
            :class="part.colour"
            :style="{ flexGrow: part.size, flexBasis: 0 }"
          />
        </div>
        <ul class="flex flex-wrap gap-x-6 gap-y-1 text-sm">
          <li v-for="part in parts" :key="part.id" class="flex items-center gap-2 text-toned">
            <span class="size-2.5 rounded-xs" :class="part.colour" aria-hidden="true" />{{ t(`space.part.${part.id}`) }}
            <span class="font-medium text-highlighted">{{ bytes(part.size) }}</span>
          </li>
        </ul>
      </div>

      <div class="surface divide-y divide-default">
        <div class="flex items-center gap-4 px-5 py-3">
          <UCheckbox
            v-model="oldCopies"
            :label="t('space.oldTitle')"
            :description="t('space.oldText')"
            :disabled="!space.possible || !space.oldCopies.there"
            class="min-w-0 flex-1"
            data-testid="space-old"
          />
          <span class="text-sm text-toned">{{ space.oldCopies.there ? bytes(space.oldCopies.there) : t('space.gone') }}</span>
        </div>
        <div v-if="space.voices.length" class="space-y-2 px-5 py-3">
          <div class="flex flex-wrap items-start gap-x-4 gap-y-2">
            <div class="min-w-0 flex-1 basis-64">
              <h3 class="text-sm font-medium text-highlighted">{{ t('space.voicesTitle') }}</h3>
              <p class="max-w-prose text-sm text-muted">{{ t('space.voicesText') }}</p>
            </div>
            <UButton v-if="sum(others) > 0" size="sm" color="neutral" variant="outline" :disabled="!space.possible" @click="chooseOthers">{{ t('space.chooseOthers') }}</UButton>
          </div>
          <ul>
            <li v-for="voice in space.voices" :key="voice.id" class="flex items-center gap-4 py-1.5" :data-testid="`voice-${voice.tag ?? voice.id}`">
              <UCheckbox
                :model-value="voices.has(voice.id)"
                :label="nameOf(voice)"
                :disabled="!space.possible || voice.keep === 'always' || !voice.room.there"
                @update:model-value="toggle(voice.id, $event)"
              />
              <span class="min-w-0 flex-1 text-xs text-muted">{{ voice.keep ? t(`space.keep.${voice.keep}`) : '' }}</span>
              <span class="text-sm text-toned">{{ voice.room.there ? bytes(voice.room.there) : t('space.gone') }}</span>
            </li>
          </ul>
        </div>
        <div class="flex flex-wrap items-center gap-3 px-5 py-3">
          <p class="min-w-0 flex-1 basis-40 text-sm text-toned" aria-live="polite">{{ chosen > 0 ? t('space.chosen', { size: bytes(chosen) }) : t('space.nothingChosen') }}</p>
          <UButton icon="nucleo:ssd" :disabled="!chosen || !space.possible || store.locked" :loading="busy === 'empty'" data-testid="space-empty" @click="empty">{{ t('space.empty') }}</UButton>
        </div>
      </div>

      <div v-if="gone > 0" class="surface flex flex-wrap items-center gap-4 px-5 py-3">
        <div class="min-w-0 flex-1 basis-72">
          <h3 class="text-sm font-medium text-highlighted">{{ t('space.backTitle') }}</h3>
          <p class="max-w-prose text-sm text-muted">{{ back }}</p>
        </div>
        <UButton v-if="store.game?.store === 'steam'" color="neutral" variant="outline" :disabled="store.locked" @click="run('check', api.checkGameFiles)">{{ t('space.backButton') }}</UButton>
      </div>
      <p class="max-w-prose text-xs text-muted">
        {{ t('space.proof') }} <ExternalLink url="https://github.com/nanafy/bl-slim">bl-slim</ExternalLink>
      </p>
    </template>
  </section>
</template>
