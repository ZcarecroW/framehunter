<script setup lang="ts">
import { useColorMode } from '@vueuse/core'
import { open } from '@tauri-apps/plugin-dialog'
import { computed, onMounted, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AppInfo } from '@/bindings/AppInfo'
import type { FolderName } from '@/bindings/FolderName'
import type { PlayOptions } from '@/bindings/PlayOptions'
import type { RecordAccess } from '@/bindings/RecordAccess'
import ExternalLink from '@/components/ExternalLink.vue'
import SettingsCard from '@/components/SettingsCard.vue'
import UpdateCard from '@/components/UpdateCard.vue'
import { useAutostart } from '@/composables/useAutostart'
import { useConfirm } from '@/composables/useConfirm'
import { useErrorToast } from '@/composables/useErrorToast'
import { useWork } from '@/composables/useWork'
import { useZoom, ZOOM_STEPS } from '@/composables/useZoom'
import type { LocaleSetting } from '@/i18n'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'
import { useSettingsStore } from '@/stores/settings'

const { t } = useI18n()
const settings = useSettingsStore()
const store = useHunterStore()
// `store` holds the user's choice ('auto' | 'light' | 'dark'); the mode itself is derived.
const colorModeChoice = useColorMode().store
const autostart = useAutostart()
const zoom = useZoom()
const showError = useErrorToast()
const confirm = useConfirm()
const { busy, run } = useWork()

const about = shallowRef<AppInfo | null>(null)
const access = ref<RecordAccess | null>(null)
const programs = ref<string[]>([])

onMounted(async () => {
  await autostart.refresh().catch(showError)
  about.value = await api.appInfo().catch(() => null)
  access.value = await api.recordAccess().catch(() => null)
  const free = (await api.pcCheck().catch(() => null))?.findings.map((one) => one.check).find((check) => check.kind === 'memoryFree')
  programs.value = free?.kind === 'memoryFree' ? free.programs.map((one) => one.name) : []
})

const zoomLevels = ZOOM_STEPS.map((value) => ({ label: `${Math.round(value * 100)} %`, value }))
const zoomLevel = computed({ get: () => settings.zoom, set: (value: number) => void zoom.apply(value) })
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

const play = computed(() => store.settings?.play)
const setPlay = (change: Partial<PlayOptions>) => play.value && store.saveSettings({ play: { ...play.value, ...change } }).catch(showError)
const closing = computed({ get: () => play.value?.close ?? [], set: (close: string[]) => void setPlay({ close }) })
const closable = computed(() => [...new Set([...closing.value, ...programs.value])])
const addProgram = (name: string) => {
  const exe = /\.exe$/i.test(name.trim()) ? name.trim() : `${name.trim()}.exe`
  closing.value = [...closing.value, exe]
}

async function pickGame() {
  const folder = await open({ directory: true, title: t('game.pickTitle') })
  if (folder) await run('pick', () => store.pickGame(folder))
}
const folders: FolderName[] = ['game', 'config', 'saves', 'data']

async function setAccess(member: boolean) {
  const text = member ? { title: t('record.allowTitle'), description: t('record.allowText'), confirmLabel: t('record.allowOk') } : { title: t('record.forbidTitle'), description: t('record.forbidText'), confirmLabel: t('record.forbidOk') }
  if (await confirm(text)) access.value = (await run('access', () => api.setRecordAccess(member))) ?? access.value
}
</script>

<template>
  <UDashboardPanel id="settings">
    <template #header><UDashboardNavbar :title="t('settings.title')" /></template>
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

        <UpdateCard />

        <SettingsCard v-if="play" :title="t('settings.playing')" :description="t('settings.playingText')">
          <UFormField :label="t('settings.close')" :description="t('settings.closeText')" orientation="horizontal">
            <USelectMenu v-model="closing" multiple create-item :items="closable" :placeholder="t('settings.closeNone')" class="w-64" @create="addProgram" />
          </UFormField>
          <UFormField v-if="closing.length" :label="t('settings.reopen')" orientation="horizontal">
            <USwitch :model-value="play.reopen" @update:model-value="setPlay({ reopen: $event })" />
          </UFormField>
          <UFormField :label="t('settings.notice')" :description="t('settings.noticeText')" orientation="horizontal">
            <USwitch :model-value="store.settings?.noticeGame ?? false" @update:model-value="store.saveSettings({ noticeGame: $event }).catch(showError)" />
          </UFormField>
          <UFormField v-if="autostart.available" :label="t('settings.startup')" :description="t('settings.startupHint')" orientation="horizontal">
            <USwitch :model-value="autostart.enabled.value" data-testid="startup" @update:model-value="autostart.set($event).catch(showError)" />
          </UFormField>
          <UFormField v-if="access" :label="t('settings.recording')" :description="t(`settings.access.${access}`)" orientation="horizontal">
            <UButton color="neutral" variant="outline" :loading="busy === 'access'" @click="setAccess(access === 'ask')">{{ t(access === 'ask' ? 'record.allow' : 'record.forbidOk') }}</UButton>
          </UFormField>
        </SettingsCard>

        <SettingsCard :title="t('settings.game')">
          <div class="flex flex-wrap items-center gap-4">
            <div class="min-w-0 flex-1 basis-64">
              <p class="font-medium text-highlighted">{{ t('settings.gameFolder') }}</p>
              <p class="selectable text-sm wrap-anywhere text-muted">{{ store.game?.folder ?? t('game.missingTitle') }}</p>
            </div>
            <UButton color="neutral" variant="outline" icon="nucleo:folder-open" :loading="busy === 'pick'" @click="pickGame">{{ t('settings.change') }}</UButton>
          </div>
          <div class="flex flex-wrap items-center gap-2">
            <p class="mr-auto font-medium text-highlighted">{{ t('settings.openFolder') }}</p>
            <UButton v-for="name in folders" :key="name" size="sm" color="neutral" variant="outline" @click="run('open', () => api.openFolder(name))">{{ t(`settings.folder.${name}`) }}</UButton>
          </div>
        </SettingsCard>

        <SettingsCard :title="t('settings.about')">
          <div class="space-y-2 text-sm">
            <p class="font-medium text-highlighted">FrameHunter {{ about?.version }}</p>
            <p class="max-w-prose text-muted">{{ t('settings.aboutText') }}</p>
            <p class="flex flex-wrap gap-x-4 gap-y-1">
              <ExternalLink url="https://github.com/ZcarecroW/framehunter">{{ t('settings.source') }}</ExternalLink>
              <ExternalLink url="https://github.com/ZcarecroW/framehunter/issues">{{ t('settings.report') }}</ExternalLink>
              <ExternalLink url="https://github.com/ZcarecroW/framehunter/blob/main/THIRD-PARTY.md">{{ t('settings.thirdParty') }}</ExternalLink>
            </p>
          </div>
        </SettingsCard>
      </div>
    </template>
  </UDashboardPanel>
</template>
