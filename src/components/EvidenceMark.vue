<script setup lang="ts">
// How sure we are. Honest marks are a rule of this app: nothing unproven looks like a fact.
import { useI18n } from 'vue-i18n'
import type { Evidence } from '@/bindings/Evidence'

defineProps<{ evidence: Evidence }>()
const { t } = useI18n()

const icons: Record<Evidence, string> = {
  live: 'nucleo:shield-check',
  measured: 'nucleo:gauge-4',
  official: 'nucleo:award-medal',
  file: 'nucleo:file',
  community: 'nucleo:users',
  theory: 'nucleo:flask',
}
</script>

<template>
  <UTooltip :text="t(`evidence.${evidence}.short`)">
    <span class="inline-flex items-center gap-1.5 whitespace-nowrap text-xs text-toned">
      <UIcon :name="icons[evidence]" class="size-3.5 text-muted" />
      {{ t(`evidence.${evidence}.name`) }}
    </span>
  </UTooltip>
</template>
