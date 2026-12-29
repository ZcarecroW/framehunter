<script setup lang="ts">
// While the game runs nothing is written. One sentence instead of dead switches without a reason.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const store = useHunterStore()
const text = computed(() => {
  if (store.running) return t('game.lockedRunning')
  return store.game?.busy ? t('game.lockedBusy') : t('game.lockedSession')
})
</script>

<template>
  <UAlert v-if="store.locked" color="neutral" variant="subtle" icon="nucleo:lock" :description="text" data-testid="locked" />
</template>
