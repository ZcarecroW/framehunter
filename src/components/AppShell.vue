<script setup lang="ts">
import type { NavigationMenuItem } from '@nuxt/ui'
import { computed, onBeforeUnmount, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import type { PlayState } from '@/bindings/PlayState'
import type { UpdateState } from '@/bindings/UpdateState'
import ColorModeSwitch from '@/components/ColorModeSwitch.vue'
import { useErrorToast } from '@/composables/useErrorToast'
import { useSystemState } from '@/composables/useSystemState'
import { useUpdates } from '@/composables/useUpdates'
import { useZoom } from '@/composables/useZoom'
import { rememberView, startBackgroundEvents } from '@/lib/background'
import { modKey } from '@/lib/platform'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const router = useRouter()
const zoom = useZoom()
const system = useSystemState()
const store = useHunterStore()
const updates = useUpdates()
const showError = useErrorToast()

const items = computed<NavigationMenuItem[][]>(() => [
  [
    { label: t('nav.home'), icon: 'nucleo:house-4', to: '/', exact: true },
    { label: t('nav.switches'), icon: 'nucleo:sliders-3', to: '/switches', badge: store.onCount || undefined },
    { label: t('nav.stutters'), icon: 'nucleo:chart-activity-2', to: '/stutters' },
    { label: t('nav.mods'), icon: 'nucleo:puzzle-piece', to: '/mods' },
    { label: t('nav.care'), icon: 'nucleo:first-aid-kit', to: '/care' },
  ],
  [
    { label: t('nav.myths'), icon: 'nucleo:ghost', to: '/myths' },
    { label: t('nav.history'), icon: 'nucleo:history', to: '/history' },
    { label: t('nav.settings'), icon: 'nucleo:gear', to: '/settings', kbds: [modKey(), ','], chip: store.update?.version ? { color: 'primary' as const } : undefined },
  ],
])

// Keys are written as the character they produce (Nuxt UI matches `event.key`): 'meta_,' -
// 'meta_comma' never fires. Avoid ctrl_alt_* / meta_alt_*: on Windows Ctrl+Alt = AltGr, so on German
// layouts ctrl_alt_q/e/7… never fire (WebView2 reports @ € { without Ctrl/Alt) - use meta_shift_*.
// Zoom: '+' on German layouts, '=' (the unshifted plus key) on US layouts.
// `usingInput`: they work while the caret is in a text field too. Without it they also stay dead on
// Linux once a focused field is removed (WebKit fires no blur, Nuxt UI goes on seeing the field).
defineShortcuts({
  'meta_,': { usingInput: true, handler: () => router.push('/settings') },
  'meta_+': { usingInput: true, handler: () => zoom.zoomIn() },
  'meta_=': { usingInput: true, handler: () => zoom.zoomIn() },
  'meta_-': { usingInput: true, handler: () => zoom.zoomOut() },
  meta_0: { usingInput: true, handler: () => zoom.reset() },
})

async function refresh() {
  await store.load()
  await store.refreshEntries()
}
/** The game was started or closed, by whomever. */
async function gameChanged() {
  await store.refreshGame()
  if (!store.running) await store.refreshEntries()
}

// The interface is unloaded while nobody looks (minimized for long, tray) and rebuilt when opened.
// Remember the view; replay events Rust queued meanwhile (`handlers`); re-read live data after a
// freeze (`onResync`).
rememberView(router)
let unlisten: (() => void)[] = []
onMounted(async () => {
  const quietly = (job: () => Promise<unknown>) => () => void job().catch(showError)
  unlisten = await startBackgroundEvents(
    {
      'app://play': (state: PlayState) => {
        const ended = store.play?.phase != null && state.phase === null
        store.play = state
        if (ended) quietly(gameChanged)()
      },
      'app://game': quietly(gameChanged),
      'app://update': (state: UpdateState) => (store.update = state),
      'app://check-updates': () => {
        void router.push('/settings')
        quietly(updates.check)()
      },
    },
    () => {
      void system.refresh()
      quietly(refresh)()
    },
  )
})
onBeforeUnmount(() => unlisten.forEach((u) => u()))
</script>

<template>
  <UDashboardGroup storage="local" storage-key="fabula-shell" unit="px" class="fabula-shell">
    <UDashboardSidebar collapsible resizable :min-size="200" :default-size="240" :max-size="360">
      <template #default="{ collapsed }">
        <UNavigationMenu :collapsed="collapsed" :items="items" orientation="vertical" tooltip />
      </template>

      <template #footer="{ collapsed }">
        <ColorModeSwitch v-if="!collapsed" />
      </template>
    </UDashboardSidebar>

    <RouterView />
  </UDashboardGroup>
</template>
