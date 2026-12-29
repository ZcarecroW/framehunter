<script setup lang="ts">
// Before and after. A difference only counts when it is larger than what happens from run to run anyway.
import { computed, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Change } from '@/bindings/Change'
import type { Comparison } from '@/bindings/Comparison'
import type { Recording } from '@/bindings/Recording'
import { useErrorToast } from '@/composables/useErrorToast'
import { useWords } from '@/composables/useWords'
import { api } from '@/lib/ipc'

const props = defineProps<{ recordings: Recording[] }>()
const { t } = useI18n()
const { number, date } = useWords()
const showError = useErrorToast()

const before = shallowRef<number[]>([])
const after = shallowRef<number[]>([])
const result = shallowRef<Comparison | null>(null)
const items = (other: number[]) =>
  props.recordings.filter((one) => !other.includes(one.id)).map((one) => ({ label: one.note ? `${one.note} · ${date(one.id)}` : date(one.id), value: one.id }))

watch([before, after], async () => {
  result.value = null
  if (!before.value.length || !after.value.length) return
  result.value = await api.compareRecordings(before.value, after.value).catch((error) => (showError(error), null))
})

const icons = { better: 'nucleo:arrow-up', same: 'nucleo:minus', worse: 'nucleo:arrow-down' } as const
const tones = { better: 'text-success', same: 'text-muted', worse: 'text-error' } as const
const tiles = computed(() => {
  const all = result.value
  if (!all) return []
  const tile = (id: string, change: Change, digits: number) => ({ id, change, digits })
  return [tile('average', all.fps, 0), tile('low', all.low, 0), tile('perMinute', all.hitches, 1)]
})
const verdict = computed(() => {
  const looks = tiles.value.map((one) => one.change.outlook)
  if (!looks.length) return null
  if (looks.every((one) => one === 'same')) return 'same'
  if (looks.includes('better') && looks.includes('worse')) return 'mixed'
  return looks.includes('better') ? 'better' : 'worse'
})
</script>

<template>
  <section class="space-y-3">
    <div class="space-y-0.5">
      <h2 class="heading">{{ t('compare.title') }}</h2>
      <p class="max-w-prose text-sm text-muted">{{ t('compare.text') }}</p>
    </div>
    <div class="surface space-y-5 p-5">
      <div class="grid gap-4 sm:grid-cols-2">
        <UFormField :label="t('compare.before')">
          <USelectMenu v-model="before" multiple value-key="value" :items="items(after)" :search-input="recordings.length > 8" :placeholder="t('compare.pick')" class="w-full" data-testid="compare-before" />
        </UFormField>
        <UFormField :label="t('compare.after')">
          <USelectMenu v-model="after" multiple value-key="value" :items="items(before)" :search-input="recordings.length > 8" :placeholder="t('compare.pick')" class="w-full" data-testid="compare-after" />
        </UFormField>
      </div>
      <template v-if="verdict">
        <p class="font-medium text-highlighted" aria-live="polite">{{ t(`compare.verdict.${verdict}`) }}</p>
        <dl class="grid gap-3 sm:grid-cols-3">
          <div v-for="tile in tiles" :key="tile.id" class="rounded-md p-3 ring ring-default">
            <dt class="text-sm text-muted">{{ t(`measure.${tile.id}`) }}</dt>
            <dd class="flex items-baseline gap-2">
              <span class="text-sm text-muted">{{ number(tile.change.before, tile.digits) }}</span>
              <UIcon name="nucleo:arrow-right" class="size-3.5 self-center text-muted" />
              <span class="text-xl font-semibold text-highlighted">{{ number(tile.change.after, tile.digits) }}</span>
            </dd>
            <dd class="flex items-center gap-1.5 text-xs text-toned">
              <UIcon :name="icons[tile.change.outlook]" class="size-3.5" :class="tones[tile.change.outlook]" />{{ t(`compare.outlook.${tile.change.outlook}`) }}
            </dd>
          </div>
        </dl>
      </template>
    </div>
  </section>
</template>
