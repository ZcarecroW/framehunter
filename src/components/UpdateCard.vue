<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { UpdateInterval } from '@/bindings/UpdateInterval'
import ExternalLink from '@/components/ExternalLink.vue'
import SettingsCard from '@/components/SettingsCard.vue'
import { useConfirm } from '@/composables/useConfirm'
import { useErrorToast } from '@/composables/useErrorToast'
import { useSystemState } from '@/composables/useSystemState'
import { useUiHold } from '@/composables/useUiHold'
import { useUpdates } from '@/composables/useUpdates'
import { useWords } from '@/composables/useWords'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const { ago } = useWords()
const store = useHunterStore()
const confirm = useConfirm()
const system = useSystemState()
const showError = useErrorToast()
const updates = useUpdates()
useUiHold(() => updates.installing.value)

const intervals = computed(() =>
  (['everyStart', 'daily', 'weekly', 'monthly', 'never'] as const satisfies readonly UpdateInterval[]).map((value) => ({ label: t(`updates.every.${value}`), value })),
)
const interval = computed({
  get: () => store.settings?.updateEvery ?? 'daily',
  set: (updateEvery) => void store.saveSettings({ updateEvery }).catch(showError),
})
const state = computed(() => store.update)

/** On a metered connection the user decides about the download. */
async function install() {
  const { metered } = await system.refresh()
  if (metered && !(await confirm({ title: t('settings.meteredTitle'), description: t('settings.meteredText'), confirmLabel: t('settings.meteredOk') }))) return
  await updates.install().catch(showError)
}
</script>

<template>
  <SettingsCard :title="t('updates.title')" :description="t('updates.text')">
    <div class="space-y-3">
      <div class="flex flex-wrap items-center gap-4">
        <div class="min-w-0 flex-1 basis-60">
          <p class="font-medium text-highlighted">{{ state?.version ? t('updates.available', { version: state.version }) : t('updates.current', { version: state?.runningVersion ?? '' }) }}</p>
          <p class="text-sm text-muted">
            {{ state?.checked ? t('updates.checked', { ago: ago(state.checked) }) : t('updates.neverChecked') }}<template v-if="state"> · {{ t('updates.list', { n: state.list }) }}</template>
          </p>
        </div>
        <UButton v-if="state?.version" icon="nucleo:download" :loading="updates.installing.value" @click="install">{{ t('updates.install') }}</UButton>
        <UButton icon="nucleo:refresh" color="neutral" variant="outline" :loading="updates.checking.value" data-testid="check-updates" @click="updates.check().catch(showError)">{{ t('updates.check') }}</UButton>
      </div>
      <UProgress v-if="updates.installing.value" :model-value="updates.percent.value" :aria-label="t('updates.loading')" />
      <div v-if="state?.version" class="space-y-1 text-sm">
        <p v-if="state.notes" class="selectable max-h-48 overflow-y-auto whitespace-pre-line text-toned">{{ state.notes }}</p>
        <ExternalLink v-if="state.page" :url="state.page">{{ t('updates.page') }}</ExternalLink>
      </div>
    </div>
    <UFormField :label="t('updates.interval')" :description="t('updates.intervalText')" orientation="horizontal">
      <USelect v-model="interval" :items="intervals" class="w-48" data-testid="update-interval" />
    </UFormField>
  </SettingsCard>
</template>
