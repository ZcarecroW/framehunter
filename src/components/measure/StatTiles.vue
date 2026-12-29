<script setup lang="ts">
import { useI18n } from 'vue-i18n'
import type { Stats } from '@/bindings/Stats'
import { useWords } from '@/composables/useWords'

defineProps<{ stats: Stats }>()
const { t } = useI18n()
const { number, duration } = useWords()
</script>

<template>
  <dl class="grid grid-cols-2 gap-3 lg:grid-cols-4">
    <div class="surface p-4">
      <dt class="text-sm text-muted">{{ t('measure.average') }}</dt>
      <dd class="text-2xl font-semibold text-highlighted">{{ number(stats.fps) }}</dd>
      <dd class="text-xs text-muted">{{ t('measure.averageText') }}</dd>
    </div>
    <div class="surface p-4">
      <dt class="text-sm text-muted">{{ t('measure.low') }}</dt>
      <dd class="text-2xl font-semibold text-highlighted">{{ number(stats.low) }}</dd>
      <dd class="text-xs text-muted">{{ t('measure.lowText') }}</dd>
    </div>
    <div class="surface p-4">
      <dt class="text-sm text-muted">{{ t('measure.perMinute') }}</dt>
      <dd class="text-2xl font-semibold text-highlighted">{{ number(stats.hitchesPerMinute, 1) }}</dd>
      <dd class="text-xs text-muted">{{ t('measure.perMinuteText') }}</dd>
    </div>
    <div class="surface p-4">
      <dt class="text-sm text-muted">{{ t('measure.length') }}</dt>
      <dd class="text-2xl font-semibold text-highlighted">{{ duration(stats.seconds) }}</dd>
      <dd class="text-xs text-muted">{{ t('measure.lengthText') }}</dd>
    </div>
  </dl>
</template>
