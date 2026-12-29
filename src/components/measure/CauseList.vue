<script setup lang="ts">
// Where the hitches come from, the largest share first, and what helps against each cause.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Analysis } from '@/bindings/Analysis'
import type { Cause } from '@/bindings/Cause'
import { useWords } from '@/composables/useWords'
import { useHunterStore } from '@/stores/hunter'

const props = defineProps<{ analysis: Analysis }>()
const picked = defineModel<Cause | null>('cause', { default: null })
const { t } = useI18n()
const { say, number } = useWords()
const store = useHunterStore()

/** Optimizations that act on a cause. Only ids of the catalogue; one that is missing there is left out. */
const HELP: Record<Cause, string[]> = {
  shaders: ['nvidia-shader-cache'],
  chipMemory: ['textures', 'light-memory', 'upscaling'],
  mainMemory: ['distance'],
  chip: ['upscaling', 'lighting', 'shading', 'frame-limit'],
  otherProgram: [],
  game: ['frame-limit', 'foliage', 'critters', 'frame-generation-menus'],
}

const rows = computed(() => {
  const lost = new Map<Cause, { cause: Cause; count: number; ms: number; sure: number; programs: Set<string> }>()
  for (const hitch of props.analysis.hitches) {
    const row = lost.get(hitch.cause) ?? { cause: hitch.cause, count: 0, ms: 0, sure: 0, programs: new Set<string>() }
    row.count++
    row.ms += hitch.ms
    row.sure += hitch.sure ? 1 : 0
    if (hitch.program) row.programs.add(hitch.program)
    lost.set(hitch.cause, row)
  }
  const all = [...lost.values()].reduce((sum, row) => sum + row.ms, 0)
  return [...lost.values()]
    .sort((a, b) => b.ms - a.ms)
    .map((row) => ({
      ...row,
      share: row.ms / all,
      isSure: row.sure === row.count,
      help: HELP[row.cause].flatMap((id) => {
        const [tweak, entry] = [store.tweak(id), store.entry(id)]
        return tweak && entry?.hurdle === null ? [tweak] : []
      }),
    }))
})
</script>

<template>
  <ul class="surface divide-y divide-default overflow-hidden" data-testid="causes">
    <li v-for="row in rows" :key="row.cause">
      <button
        type="button"
        class="block w-full space-y-2 px-5 pt-4 pb-3 text-left hover:bg-elevated focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-primary"
        :aria-pressed="picked === row.cause"
        :title="t('measure.showCause')"
        @click="picked = picked === row.cause ? null : row.cause"
      >
        <span class="flex flex-wrap items-baseline justify-between gap-x-4">
          <span class="font-medium text-highlighted">{{ t(`cause.${row.cause}.name`) }}</span>
          <span class="text-sm text-toned">{{ t('measure.causeCount', { n: row.count, share: number(row.share * 100) }, row.count) }}</span>
        </span>
        <span class="block h-1.5 overflow-hidden rounded-full bg-accented" aria-hidden="true">
          <span class="block h-full rounded-full bg-(--ui-text-toned) forced-colors:bg-[CanvasText]" :style="{ width: `${Math.max(row.share * 100, 1)}%` }" />
        </span>
      </button>
      <div class="space-y-2 px-5 pb-4 text-sm">
        <p class="max-w-prose text-default">{{ t(`cause.${row.cause}.text`) }}<template v-if="row.programs.size"> {{ t('measure.programs', { names: [...row.programs].join(', ') }) }}</template></p>
        <p class="max-w-prose text-muted">{{ t(row.isSure ? 'measure.sure' : 'measure.likely') }}</p>
        <p v-if="row.help.length" class="flex flex-wrap items-center gap-2">
          <span class="text-muted">{{ t('measure.helps') }}</span>
          <UButton v-for="tweak in row.help" :key="tweak.id" size="sm" color="neutral" variant="outline" :to="tweak.outside ? '/switches?view=outside' : '/switches?view=all'">{{ say(tweak.name) }}</UButton>
        </p>
      </div>
    </li>
  </ul>
</template>
