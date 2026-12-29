<script setup lang="ts">
import type { DropdownMenuItem } from '@nuxt/ui'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Conflict } from '@/bindings/Conflict'
import type { DatabaseEntry } from '@/bindings/DatabaseEntry'
import type { ModEntry } from '@/bindings/ModEntry'
import ModHints from '@/components/mods/ModHints.vue'
import { useConfirm } from '@/composables/useConfirm'
import { useErrorToast } from '@/composables/useErrorToast'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'

const props = defineProps<{ mod: ModEntry; conflicts: Conflict[]; names: Map<string, string>; entry?: DatabaseEntry; newer: boolean }>()
const emit = defineEmits<{ changed: []; update: [] }>()
const { t } = useI18n()
const store = useHunterStore()
const confirm = useConfirm()
const toast = useToast()
const showError = useErrorToast()
const { busy, run } = useWork()

const one = computed(() => props.mod.one)
const page = computed(() => props.entry?.page ?? (one.value.about.nexus ? `https://www.nexusmods.com/borderlands4/mods/${one.value.about.nexus}` : null))
const olderBuild = computed(() => one.value.on && one.value.build !== null && store.game?.build != null && one.value.build !== store.game.build)
const facts = computed(() =>
  [one.value.about.version, t(`mods.kind.${one.value.kind}`), one.value.about.authors, one.value.about.coop && coop(one.value.about.coop)].filter(Boolean).join(' · '),
)
const COOP = ['ClientSide', 'HostOnly', 'RequiresAllPlayers', 'Incompatible']
const coop = (text: string) => (COOP.includes(text) ? t(`mods.coop.${text}`) : null)

const warnings = computed(() => {
  const list: string[] = []
  if (props.mod.state === 'missing') list.push(t('mods.stateMissing'))
  if (props.mod.state === 'changed') list.push(t('mods.stateChanged'))
  if (olderBuild.value) list.push(t('mods.olderBuild'))
  for (const conflict of props.conflicts) {
    const other = props.names.get(conflict.winner === one.value.id ? conflict.loser : conflict.winner) ?? '?'
    if (!conflict.files) list.push(t('mods.maybeConflict', { other, kinds: conflict.maybe.join(', ') }))
    else list.push(t(conflict.winner === one.value.id ? 'mods.conflictWins' : 'mods.conflictLoses', { other, n: conflict.files }, conflict.files))
  }
  return list
})

function tellLeft(left: string[] | undefined) {
  if (left?.length) toast.add({ title: t('mods.leftTitle'), description: t('mods.leftText', { files: left.join(', ') }), color: 'warning', icon: 'nucleo:circle-warning' })
}
async function turn(on: boolean) {
  tellLeft(await run('switch', () => api.switchMod(one.value.id, on)))
  emit('changed')
}
/** Off and on again brings missing files back. */
async function repair() {
  await run('switch', async () => {
    await api.switchMod(one.value.id, false)
    await api.switchMod(one.value.id, true)
  })
  emit('changed')
}
async function remove() {
  if (!(await confirm({ title: t('mods.removeTitle', { name: one.value.name }), description: t('mods.removeText'), confirmLabel: t('common.remove'), danger: true }))) return
  tellLeft(await run('remove', () => api.removeMod(one.value.id)))
  emit('changed')
}
const menu = computed<DropdownMenuItem[][]>(() => [
  [
    ...(page.value ? [{ label: t('mods.openPage'), icon: 'nucleo:arrow-up-right', onSelect: () => void openUrl(page.value!).catch(showError) }] : []),
    ...(props.mod.state === 'missing' ? [{ label: t('mods.repair'), icon: 'nucleo:refresh', onSelect: () => void repair() }] : []),
  ],
  [{ label: t('common.remove'), icon: 'nucleo:trash', color: 'error' as const, disabled: one.value.on && store.locked, onSelect: () => void remove() }],
])
</script>

<template>
  <li class="flex items-start gap-4 px-5 py-4" :data-testid="`mod-${one.id}`">
    <UIcon :name="one.kind === 'sdk' ? 'nucleo:code' : 'nucleo:box'" class="mt-0.5 size-5 shrink-0 text-muted" />
    <div class="min-w-0 flex-1 space-y-1.5">
      <div>
        <h3 class="font-medium wrap-anywhere text-highlighted">{{ one.name }}</h3>
        <p class="text-xs wrap-anywhere text-muted">{{ facts }}</p>
      </div>
      <p v-if="one.about.text" class="text-sm wrap-anywhere text-muted">{{ one.about.text }}</p>
      <ModHints :about="one.about" />
      <p v-for="warning in warnings" :key="warning" class="flex gap-1.5 text-sm text-toned">
        <UIcon name="nucleo:circle-warning" class="mt-0.5 size-4 shrink-0 text-warning" />{{ warning }}
      </p>
    </div>
    <div class="flex shrink-0 items-center gap-2">
      <UButton v-if="newer" size="sm" color="neutral" variant="outline" icon="nucleo:download" :disabled="one.on && store.locked" @click="emit('update')">{{ t('mods.update', { version: entry?.about.version }) }}</UButton>
      <USwitch :model-value="one.on" :disabled="store.locked" :loading="busy !== null" :aria-label="one.name" @update:model-value="turn" />
      <UDropdownMenu :items="menu" :content="{ align: 'end' }"><UButton color="neutral" variant="ghost" icon="nucleo:dots" :aria-label="t('common.more')" /></UDropdownMenu>
    </div>
  </li>
</template>
