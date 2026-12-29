<script setup lang="ts">
// Exactly what will be written, before it is written.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Outcome } from '@/bindings/Outcome'
import { useWords } from '@/composables/useWords'
import { targetText } from '@/lib/steps'
import { useHunterStore } from '@/stores/hunter'

const props = defineProps<{ outcome: Outcome; confirmLabel: string }>()
const emit = defineEmits<{ close: [boolean] }>()
const { t } = useI18n()
const { say, level } = useWords()
const store = useHunterStore()

const rows = computed(() =>
  props.outcome.steps.map((step, i) => {
    const tweak = store.tweak(step.switch)
    // The menu's file only holds what differs from the preset: then the preset says what is set now
    const isMenu = step.target.kind === 'graphics'
    const preset = isMenu && step.now === null ? store.entry(step.switch)?.now : null
    const text = (value: string | null) => (value !== null && isMenu ? level(value) : value)
    return {
      ...targetText(step.target, t),
      i,
      step,
      title: tweak ? say(tweak.name) : step.switch,
      now: preset ? t('plan.preset', { level: level(preset) }) : (text(step.now) ?? t('plan.nothing')),
      after: text(step.then) ?? t(preset === null && isMenu ? 'plan.asPreset' : 'plan.removed'),
    }
  }),
)
const changes = computed(() => rows.value.filter((row) => row.step.kind === 'change').length)
</script>

<template>
  <UModal :title="t('plan.title')" :description="t('plan.text', { n: changes }, changes)" :ui="{ content: 'max-w-3xl' }" @update:open="emit('close', false)">
    <template #body>
      <!-- Can take the focus, so that the arrow keys scroll a long plan -->
      <div tabindex="0" role="region" :aria-label="t('plan.title')" class="-m-2 rounded-lg p-2 focus-visible:outline-2 focus-visible:outline-primary">
        <table class="selectable w-full text-left text-sm" data-testid="plan">
          <thead>
            <tr class="text-xs text-muted">
              <th class="pb-2 font-medium">{{ t('plan.what') }}</th>
              <th class="pb-2 pl-4 font-medium">{{ t('plan.place') }}</th>
              <th class="pb-2 pl-4 font-medium">{{ t('plan.now') }}</th>
              <th class="pb-2 pl-4 font-medium">{{ t('plan.then') }}</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-default border-t border-default">
            <tr v-for="row in rows" :key="row.i" class="align-top" :class="row.step.kind !== 'change' && 'text-muted'">
              <td class="py-2 text-highlighted">{{ row.title }}</td>
              <td class="py-2 pl-4 font-mono text-xs wrap-anywhere">
                <div class="text-muted">{{ row.place }}</div>
                {{ row.name }}
              </td>
              <td class="py-2 pl-4 text-toned">{{ row.now }}</td>
              <td class="py-2 pl-4 text-highlighted">
                <template v-if="row.step.kind === 'already'">{{ t('plan.already') }}</template>
                <template v-else-if="row.step.kind === 'foreign'">{{ t('plan.foreign') }}</template>
                <template v-else>{{ row.after }}</template>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </template>
    <template #footer>
      <p class="min-w-0 flex-1 text-xs text-muted">{{ t('plan.promise') }}</p>
      <UButton color="neutral" variant="outline" @click="emit('close', false)">{{ t('confirm.cancel') }}</UButton>
      <UButton data-testid="plan-confirm" @click="emit('close', true)">{{ confirmLabel }}</UButton>
    </template>
  </UModal>
</template>
