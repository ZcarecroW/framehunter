<script setup lang="ts">
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { open } from '@tauri-apps/plugin-dialog'
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import type { Database } from '@/bindings/Database'
import type { DatabaseEntry } from '@/bindings/DatabaseEntry'
import type { ModsView } from '@/bindings/ModsView'
import type { PackageView } from '@/bindings/PackageView'
import ExternalLink from '@/components/ExternalLink.vue'
import GameGate from '@/components/GameGate.vue'
import LockNotice from '@/components/LockNotice.vue'
import ModDatabase from '@/components/mods/ModDatabase.vue'
import ModRow from '@/components/mods/ModRow.vue'
import PackageDialog from '@/components/mods/PackageDialog.vue'
import SdkCard from '@/components/mods/SdkCard.vue'
import { useLoad } from '@/composables/useLoad'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'
import { isNewer } from '@/lib/versions'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const store = useHunterStore()
const { busy, run } = useWork()
const dialog = useOverlay().create(PackageDialog)

const mods = shallowRef<ModsView | null>(null)
const database = shallowRef<Database | null>(null)
const loading = ref<string | null>(null)
const dropping = ref(false)

const views = computed(() => [
  { label: t('mods.viewMine'), value: 'mine' },
  { label: t('mods.viewFind'), value: 'find' },
])
const view = computed({
  get: () => (route.query.view === 'find' ? 'find' : 'mine'),
  set: (value) => void router.replace({ query: { view: value } }),
})

/** Rows report changes at any time, also while a download runs. */
const { load } = useLoad(api.mods, (view) => (mods.value = view))
const names = computed(() => new Map(mods.value?.mods.map(({ one }) => [one.id, one.name])))
const installed = computed(() => new Set(mods.value?.mods.flatMap(({ one }) => (one.entry ? [one.entry] : []))))
const entryOf = (id: string | null) => (id ? database.value?.entries.find((one) => one.id === id) : undefined)
function hasNewer(id: string | null, version: string | null) {
  const offered = entryOf(id)?.about.version
  return Boolean(version && offered && isNewer(version, offered))
}

async function decide(found: PackageView | undefined) {
  if (!found) return
  if (await dialog.open({ view: found }).result) {
    view.value = 'mine'
    await load()
  }
}
const openPaths = async (paths: string[]) => decide(await run('open', () => api.openPackage(paths)))
async function pick() {
  const paths = await open({
    multiple: true,
    title: t('mods.pickTitle'),
    filters: [{ name: t('mods.pickFilter'), extensions: ['zip', 'sdkmod', 'pak'] }],
  })
  if (paths?.length) await openPaths(paths)
}
async function get(entry: DatabaseEntry) {
  loading.value = entry.id
  const found = await run('get', () => api.loadMod(entry.id, () => undefined))
  loading.value = null
  await decide(found)
}
async function takeOver(name: string) {
  await run('take', () => api.takeOverMod(name))
  await load()
}
async function park(on: boolean) {
  await run('park', () => api.parkMods(on))
  await load()
}

const listening = getCurrentWebview()
  .onDragDropEvent(({ payload }) => {
    dropping.value = payload.type === 'enter' || payload.type === 'over'
    if (payload.type === 'drop' && payload.paths.length && !store.missing) void openPaths(payload.paths)
  })
  .catch(() => undefined)
onBeforeUnmount(async () => (await listening)?.())
onMounted(async () => {
  if (store.missing) return
  await load()
  database.value = await api.modDatabase(false).catch(() => null)
})
</script>

<template>
  <UDashboardPanel id="mods">
    <template #header>
      <UDashboardNavbar :title="t('nav.mods')">
        <template #right>
          <UButton v-if="!store.missing" icon="nucleo:plus" color="neutral" variant="outline" :loading="busy === 'open'" data-testid="add-mod" @click="pick">{{ t('mods.addButton') }}</UButton>
        </template>
      </UDashboardNavbar>
    </template>
    <template #body>
      <div class="mx-auto w-full max-w-4xl space-y-6" data-testid="mods-page">
        <GameGate>
          <UTabs v-model="view" :items="views" :content="false" class="w-full max-w-xs" />
          <LockNotice />
          <template v-if="view === 'mine' && mods">
            <UAlert
              v-if="mods.parked"
              color="warning"
              variant="subtle"
              icon="nucleo:puzzle-piece"
              :title="t('mods.parkedTitle')"
              :description="t('mods.parkedText')"
              :actions="[{ label: t('mods.unpark'), color: 'neutral', variant: 'outline', disabled: store.locked, onClick: () => void park(false) }]"
            />
            <SdkCard :state="mods.sdk" @changed="load" />

            <section class="space-y-3">
              <h2 class="heading">{{ t('mods.mine') }}</h2>
              <ul v-if="mods.mods.length" class="surface divide-y divide-default">
                <ModRow
                  v-for="mod in mods.mods"
                  :key="mod.one.id"
                  :mod="mod"
                  :names="names"
                  :conflicts="mods.conflicts.filter((one) => one.winner === mod.one.id || one.loser === mod.one.id)"
                  :entry="entryOf(mod.one.entry)"
                  :newer="hasNewer(mod.one.entry, mod.one.about.version)"
                  @changed="load"
                  @update="get(entryOf(mod.one.entry)!)"
                />
              </ul>
              <UEmpty
                v-else
                icon="nucleo:puzzle-piece"
                :title="t('mods.emptyTitle')"
                :description="t('mods.emptyText')"
                :actions="[
                  { label: t('mods.addButton'), icon: 'nucleo:folder-open', onClick: pick },
                  { label: t('mods.viewFind'), icon: 'nucleo:magnifier', color: 'neutral', variant: 'outline', onClick: () => void (view = 'find') },
                ]"
              />
            </section>

            <section v-if="mods.foreign.length" class="space-y-3">
              <div class="space-y-0.5">
                <h2 class="heading">{{ t('mods.foreign') }}</h2>
                <p class="max-w-prose text-sm text-muted">{{ t('mods.foreignText') }}</p>
              </div>
              <ul class="surface divide-y divide-default">
                <li v-for="one in mods.foreign" :key="one.name" class="flex flex-wrap items-center gap-4 px-5 py-3">
                  <div class="min-w-0 flex-1 basis-64">
                    <p class="font-medium wrap-anywhere text-highlighted">{{ one.name }}</p>
                    <p class="text-sm text-muted">{{ t(one.vortex ? 'mods.byVortex' : one.ignored ? 'mods.ignoredFolder' : `mods.kind.${one.kind}`) }}</p>
                  </div>
                  <UButton v-if="!one.vortex" size="sm" color="neutral" variant="outline" :disabled="store.locked" :loading="busy === 'take'" @click="takeOver(one.name)">{{ t('mods.takeOver') }}</UButton>
                </li>
              </ul>
            </section>
            <p class="max-w-prose text-xs text-muted">{{ t('mods.promise') }}</p>
          </template>
          <template v-else-if="view === 'find'">
            <ModDatabase :installed="installed" :loading="loading" @get="get" />
            <p class="max-w-prose text-sm text-muted">{{ t('mods.nexus') }} <ExternalLink url="https://www.nexusmods.com/games/borderlands4">Nexus Mods</ExternalLink></p>
          </template>
        </GameGate>
      </div>
      <div v-if="dropping" class="pointer-events-none absolute inset-3 z-20 grid place-items-center rounded-xl border-2 border-dashed border-primary bg-default/85">
        <p class="flex items-center gap-3 text-lg font-medium text-highlighted"><UIcon name="nucleo:download" class="size-6 text-primary" />{{ t('mods.dropHere') }}</p>
      </div>
    </template>
  </UDashboardPanel>
</template>
