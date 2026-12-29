<script setup lang="ts">
import type { DropdownMenuItem } from '@nuxt/ui'
import { computed, onMounted, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Backup } from '@/bindings/Backup'
import type { SaveFile } from '@/bindings/SaveFile'
import type { SavesView } from '@/bindings/SavesView'
import { useConfirm } from '@/composables/useConfirm'
import { useWords } from '@/composables/useWords'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const { date, ago, bytes } = useWords()
const store = useHunterStore()
const confirm = useConfirm()
const toast = useToast()
const { busy, run } = useWork()
const saves = shallowRef<SavesView | null>(null)
const load = async () => (saves.value = (await run('load', api.saves)) ?? saves.value)
onMounted(load)

const nameOf = (file: SaveFile) => {
  const name = file.path.split('/').pop()!.replace(/\.sav$/, '')
  if (name === 'profile') return t('saves.profile')
  return /^\d+$/.test(name) ? t('saves.character', { n: name }) : name
}
const isProfile = (file: SaveFile) => file.path.endsWith('/profile.sav')
const lastPlayed = computed(() => (saves.value?.current ?? []).filter((file) => !isProfile(file)).sort((a, b) => b.changed - a.changed)[0]?.path)

async function backUp() {
  const made = await run('backUp', api.backUpSaves)
  if (made === undefined) return
  toast.add({ title: t(made ? 'saves.done' : 'saves.nothingNew'), color: made ? 'success' : 'info', icon: made ? 'nucleo:circle-check' : 'nucleo:circle-info' })
  await load()
}
async function restore(backup: Backup) {
  const yes = await confirm({ title: t('saves.restoreTitle', { date: date(backup.id) }), description: t('saves.restoreText'), confirmLabel: t('saves.restoreOk') })
  if (!yes) return
  const done = await run('restore', async () => (await api.restoreSaves(backup.id, null), true))
  if (done) toast.add({ title: t('saves.restored'), description: t('saves.restoredText'), color: 'success', icon: 'nucleo:circle-check' })
  await load()
}
async function remove(backup: Backup) {
  if (!(await confirm({ title: t('saves.removeTitle'), description: date(backup.id), confirmLabel: t('common.remove'), danger: true }))) return
  await run('remove', () => api.removeBackup(backup.id))
  await load()
}
const menu = (backup: Backup): DropdownMenuItem[] => [{ label: t('common.remove'), icon: 'nucleo:trash', color: 'error', onSelect: () => void remove(backup) }]
</script>

<template>
  <div class="space-y-8" data-testid="saves">
    <div class="flex flex-wrap items-center gap-4">
      <p class="max-w-prose min-w-0 flex-1 basis-72 text-muted">{{ t('saves.intro') }}</p>
      <UButton icon="nucleo:floppy-disk" :loading="busy === 'backUp'" :disabled="!saves?.current.length" data-testid="back-up" @click="backUp">{{ t('saves.backUp') }}</UButton>
    </div>

    <section v-if="saves?.current.length" class="space-y-3">
      <h2 class="heading">{{ t('saves.current') }}</h2>
      <ul class="surface divide-y divide-default text-sm">
        <li v-for="file in saves.current" :key="file.path" class="flex flex-wrap items-baseline gap-x-4 px-5 py-2">
          <span class="min-w-0 flex-1 basis-40 text-highlighted">{{ nameOf(file) }}<span v-if="file.path === lastPlayed" class="ml-2 text-xs text-muted">{{ t('saves.lastPlayed') }}</span></span>
          <span class="text-muted">{{ date(file.changed) }}</span>
          <span class="w-16 text-right text-muted">{{ bytes(file.bytes) }}</span>
        </li>
      </ul>
    </section>

    <section v-if="saves" class="space-y-3">
      <h2 class="heading">{{ t('saves.backups') }}</h2>
      <ul v-if="saves.backups.length" class="surface divide-y divide-default">
        <li v-for="backup in saves.backups" :key="backup.id" class="flex flex-wrap items-center gap-x-4 gap-y-2 px-5 py-3">
          <div class="min-w-0 flex-1 basis-56">
            <p class="font-medium text-highlighted">{{ date(backup.id) }}</p>
            <p class="text-sm text-muted">{{ ago(backup.id) }} · {{ t(`saves.reason.${backup.reason}`) }} · {{ t('saves.files', { n: backup.files.length }, backup.files.length) }}</p>
          </div>
          <UButton color="neutral" variant="outline" size="sm" icon="nucleo:undo" :disabled="store.locked" :loading="busy === 'restore'" @click="restore(backup)">{{ t('saves.restore') }}</UButton>
          <UDropdownMenu :items="menu(backup)" :content="{ align: 'end' }"><UButton color="neutral" variant="ghost" size="sm" icon="nucleo:dots" :aria-label="t('common.more')" /></UDropdownMenu>
        </li>
      </ul>
      <UEmpty v-else icon="nucleo:box-archive" :title="t('saves.emptyTitle')" :description="t('saves.emptyText')" />
      <p class="max-w-prose text-xs text-muted">{{ t('saves.keep') }}</p>
    </section>
  </div>
</template>
