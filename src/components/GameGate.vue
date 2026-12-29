<script setup lang="ts">
// Shows the page only when there is a game to work with; otherwise says what to do.
import { open } from '@tauri-apps/plugin-dialog'
import { useI18n } from 'vue-i18n'
import { useErrorToast } from '@/composables/useErrorToast'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const store = useHunterStore()
const showError = useErrorToast()

async function pick() {
  try {
    const folder = await open({ directory: true, title: t('game.pickTitle') })
    if (folder) await store.pickGame(folder)
  } catch (error) {
    showError(error)
  }
}
</script>

<template>
  <UEmpty
    v-if="store.missing"
    icon="nucleo:gamepad-2"
    :title="t('game.missingTitle')"
    :description="t('game.missingText')"
    :actions="[{ label: t('game.pick'), icon: 'nucleo:folder-open', onClick: pick }]"
    data-testid="game-missing"
  />
  <slot v-else />
</template>
