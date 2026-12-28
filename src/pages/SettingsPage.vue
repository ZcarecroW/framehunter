<script setup lang="ts">
import { useColorMode } from '@vueuse/core'
import { computed, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import SettingsCard from '@/components/SettingsCard.vue'
import { useAppUpdater } from '@/composables/useAppUpdater'
import { useAutostart } from '@/composables/useAutostart'
import { useConfirm } from '@/composables/useConfirm'
import { useErrorToast } from '@/composables/useErrorToast'
import { useSystemState } from '@/composables/useSystemState'
import { useZoom, ZOOM_STEPS } from '@/composables/useZoom'
import type { LocaleSetting } from '@/i18n'
import { useSettingsStore } from '@/stores/settings'

const { t } = useI18n()
const settings = useSettingsStore()
// `store` holds the user's choice ('auto' | 'light' | 'dark'); the mode itself is derived.
const colorModeChoice = useColorMode().store
const updater = useAppUpdater()
const autostart = useAutostart()
const zoom = useZoom()
const showError = useErrorToast()
const confirm = useConfirm()
const system = useSystemState()

/** On a metered connection the user decides about the download. */
async function installUpdate() {
  const { metered } = await system.refresh()
  if (
    metered &&
    !(await confirm({
      title: t('settings.meteredTitle'),
      description: t('settings.meteredText'),
      confirmLabel: t('settings.meteredOk'),
    }))
  )
    return
  await updater.installAndRelaunch()
}

onMounted(() => autostart.refresh().catch(showError))

async function setStartup(value: boolean) {
  try {
    await autostart.set(value)
  } catch (error) {
    showError(error)
  }
}

const zoomLevels = ZOOM_STEPS.map((value) => ({ label: `${Math.round(value * 100)} %`, value }))
const zoomLevel = computed({
  get: () => settings.zoom,
  set: (value: number) => void zoom.apply(value),
})

const colorModes = computed(() => [
  { label: t('settings.system'), value: 'auto', icon: 'nucleo:monitor' },
  { label: t('settings.light'), value: 'light', icon: 'nucleo:sun' },
  { label: t('settings.dark'), value: 'dark', icon: 'nucleo:moon' },
])

const languages = computed<{ label: string; value: LocaleSetting }[]>(() => [
  { label: t('settings.system'), value: 'system' },
  { label: 'Deutsch', value: 'de' },
  { label: 'English', value: 'en' },
])
</script>

<template>
  <UDashboardPanel id="settings">
    <template #header>
      <UDashboardNavbar :title="t('settings.title')" />
    </template>

    <template #body>
      <div class="mx-auto w-full max-w-3xl space-y-8" data-testid="settings-page">
        <SettingsCard :title="t('settings.appearance')">
          <UFormField :label="t('settings.colorMode')" orientation="horizontal">
            <USelect v-model="colorModeChoice" :items="colorModes" class="w-48" data-testid="color-mode" />
          </UFormField>
          <UFormField :label="t('settings.language')" orientation="horizontal">
            <USelect v-model="settings.locale" :items="languages" class="w-48" data-testid="language" />
          </UFormField>
          <UFormField :label="t('settings.zoom')" :description="t('settings.zoomHint')" orientation="horizontal">
            <USelect v-model="zoomLevel" :items="zoomLevels" class="w-48" data-testid="zoom" />
          </UFormField>
        </SettingsCard>

        <SettingsCard v-if="autostart.available" :title="t('settings.system')">
          <UFormField :label="t('settings.startup')" :description="t('settings.startupHint')" orientation="horizontal">
            <USwitch :model-value="autostart.enabled.value" data-testid="startup" @update:model-value="setStartup" />
          </UFormField>
        </SettingsCard>

        <SettingsCard :title="t('settings.updates')">
          <div class="flex flex-wrap items-center gap-3">
            <UButton
              icon="nucleo:refresh"
              color="neutral"
              variant="outline"
              :loading="updater.state.value === 'checking'"
              @click="updater.checkForUpdate"
            >
              {{ t('settings.checkUpdates') }}
            </UButton>
            <span v-if="updater.state.value === 'none'" class="text-sm text-muted">{{ t('settings.upToDate') }}</span>
            <template v-if="updater.state.value === 'available' && updater.update.value">
              <span class="text-sm">{{ t('settings.updateAvailable', { version: updater.update.value.version }) }}</span>
              <UButton icon="nucleo:download" @click="installUpdate">{{ t('settings.install') }}</UButton>
            </template>
            <UProgress v-if="updater.state.value === 'downloading'" :model-value="updater.progress.value * 100" class="w-48" />
          </div>
          <UAlert
            v-if="updater.state.value === 'error'"
            color="error"
            variant="subtle"
            icon="nucleo:triangle-warning"
            :description="t('settings.updateError', { message: updater.error.value })"
          />
        </SettingsCard>
      </div>
    </template>
  </UDashboardPanel>
</template>
