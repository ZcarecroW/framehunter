<script setup lang="ts">
// First start: a few useful choices, never more than three - everything stays changeable in the
// settings. Windows asked "Start with Windows" in the installer already; macOS (DMG) and Linux
// (AppImage/deb/rpm) have no installer dialog, so they get the autostart question here.
// Add the app's own first-start questions below the appearance choice (keep the total ≤ 3).
import { useColorMode } from '@vueuse/core'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import appIcon from '@/assets/app-icon.svg'
import { useAutostart } from '@/composables/useAutostart'
import { useErrorToast } from '@/composables/useErrorToast'
import { currentPlatform } from '@/lib/platform'
import { useSettingsStore } from '@/stores/settings'

const { t } = useI18n()
const settings = useSettingsStore()
const showError = useErrorToast()
const colorModeChoice = useColorMode().store
const autostart = useAutostart()
const askAutostart = autostart.available && currentPlatform() !== 'windows'
const startAtLogin = ref(false)

const open = computed({
  get: () => !settings.welcomeDone,
  set: (value) => {
    if (!value) settings.welcomeDone = true
  },
})

const colorModes = computed(() => [
  { label: t('settings.system'), value: 'auto' },
  { label: t('settings.light'), value: 'light' },
  { label: t('settings.dark'), value: 'dark' },
])

async function finish() {
  try {
    if (askAutostart && startAtLogin.value) await autostart.set(true)
  } catch (error) {
    showError(error)
  }
  settings.welcomeDone = true
}
</script>

<template>
  <!-- title/description also give the dialog its accessible name (visually hidden with #content) -->
  <UModal
    v-model:open="open"
    :title="t('welcome.title', { app: t('app.name') })"
    :description="t('welcome.intro')"
    :dismissible="false"
    :close="false"
  >
    <template #content>
      <div class="flex flex-col gap-5 p-6" data-testid="welcome-dialog">
        <div class="flex items-center gap-4">
          <img :src="appIcon" alt="" class="size-14 shrink-0" draggable="false" />
          <div>
            <h2 class="text-lg font-semibold text-highlighted">{{ t('welcome.title', { app: t('app.name') }) }}</h2>
            <p class="text-sm text-muted">{{ t('welcome.intro') }}</p>
          </div>
        </div>

        <UFormField :label="t('settings.colorMode')">
          <URadioGroup v-model="colorModeChoice" :items="colorModes" orientation="horizontal" variant="card" indicator="hidden" />
        </UFormField>

        <USwitch
          v-if="askAutostart"
          v-model="startAtLogin"
          :label="t('settings.startup')"
          :description="t('settings.startupHint')"
        />

        <p class="text-xs text-muted">{{ t('welcome.later') }}</p>

        <div class="flex justify-end">
          <UButton size="md" autofocus data-testid="welcome-start" @click="finish">{{ t('welcome.start') }}</UButton>
        </div>
      </div>
    </template>
  </UModal>
</template>
