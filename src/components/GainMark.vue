<script setup lang="ts">
// How strong an optimization is, in the colours of loot: common, uncommon, rare, epic, legendary. The bars and the word
// say the same, so nobody depends on the colour.
import { useI18n } from 'vue-i18n'

defineProps<{ gain: number; percent?: number | null }>()
const { t } = useI18n()

const colours = ['', 'bg-(--ui-success)', 'bg-(--ui-info)', 'bg-(--ui-secondary)', 'bg-primary']
</script>

<template>
  <span class="inline-flex items-center gap-1.5 whitespace-nowrap text-xs text-toned">
    <span class="flex h-3 items-end gap-0.5" aria-hidden="true">
      <span
        v-for="n in 4"
        :key="n"
        class="w-1 rounded-[1px] forced-colors:bg-[CanvasText]"
        :class="n <= gain ? colours[gain] : 'bg-accented forced-colors:opacity-30'"
        :style="{ height: `${n * 25}%` }"
      />
    </span>
    <span class="sr-only">{{ t('gain.label') }}:</span>
    {{ t(`gain.${gain}`) }}<template v-if="percent"> · {{ t('gain.percent', { n: percent }) }}</template>
  </span>
</template>
