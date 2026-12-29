<script setup lang="ts">
import { computed, onMounted, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { HistoryEntry } from '@/bindings/HistoryEntry'
import type { Outcome } from '@/bindings/Outcome'
import GameGate from '@/components/GameGate.vue'
import LockNotice from '@/components/LockNotice.vue'
import { useConfirm } from '@/composables/useConfirm'
import { useWords } from '@/composables/useWords'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const { say, date } = useWords()
const store = useHunterStore()
const confirm = useConfirm()
const { busy, run } = useWork()
const history = shallowRef<HistoryEntry[] | null>(null)
const result = shallowRef<Outcome | null>(null)

const load = async () => (history.value = (await run('load', api.history)) ?? [])
onMounted(async () => {
  if (store.missing) return
  await load()
  await run('entries', store.refreshEntries)
})

const names = (ids: string[]) => ids.map((id) => store.tweak(id)).map((tweak, i) => (tweak ? say(tweak.name) : ids[i])).join(', ')
/** Lines of other tools that are taken out right now. */
const cleaned = computed(() => (history.value ?? []).reduce((all, entry) => all + entry.cleaned, 0))
const changedFiles = computed(() => result.value?.files.filter((file) => !file.asBefore).map((file) => file.name) ?? [])

async function removeAll() {
  const yes = await confirm({ title: t('history.resetTitle'), description: t('history.resetText'), confirmLabel: t('history.resetOk') })
  if (!yes) return
  const outcome = await run('reset', api.removeEverything)
  if (!outcome) return
  result.value = outcome
  await store.refreshEntries()
  await load()
}
</script>

<template>
  <UDashboardPanel id="history">
    <template #header><UDashboardNavbar :title="t('nav.history')" /></template>
    <template #body>
      <div class="mx-auto w-full max-w-3xl space-y-8" data-testid="history-page">
        <GameGate>
          <LockNotice />
          <section class="surface flex flex-wrap items-center gap-4 p-5">
            <div class="min-w-0 flex-1 basis-72 space-y-1">
              <h2 class="heading">{{ t('history.reset') }}</h2>
              <p class="max-w-prose text-sm text-muted">{{ t('history.resetHint', { n: store.onCount }, store.onCount) }} <template v-if="cleaned > 0">{{ t('history.resetLines', { n: cleaned }, cleaned) }}</template></p>
            </div>
            <UButton
              icon="nucleo:undo"
              color="neutral"
              variant="outline"
              :disabled="!(store.onCount || cleaned > 0) || store.locked"
              :loading="busy === 'reset'"
              data-testid="reset-all"
              @click="removeAll"
            >
              {{ t('history.resetButton') }}
            </UButton>
          </section>
          <UAlert
            v-if="result"
            :color="changedFiles.length ? 'info' : 'success'"
            variant="subtle"
            :icon="changedFiles.length ? 'nucleo:circle-info' : 'nucleo:shield-check'"
            :title="t(changedFiles.length ? 'history.mostlyBack' : 'history.allBack')"
            :description="changedFiles.length ? t('history.mostlyBackText', { files: changedFiles.join(', ') }) : t('history.allBackText')"
            data-testid="reset-result"
          />

          <section class="space-y-3">
            <h2 class="heading">{{ t('history.title') }}</h2>
            <ol v-if="history?.length" class="surface divide-y divide-default">
              <li v-for="entry in history" :key="`${entry.time}-${entry.on}-${entry.off}`" class="flex flex-wrap gap-x-6 gap-y-1 px-5 py-3 text-sm">
                <time class="w-40 shrink-0 text-muted">{{ date(entry.time) }}</time>
                <div class="min-w-0 flex-1 basis-60 space-y-0.5">
                  <p v-if="entry.on.length" class="flex gap-2"><UIcon name="nucleo:plus" class="mt-0.5 size-4 shrink-0 text-success" /><span class="sr-only">{{ t('history.on') }}</span>{{ names(entry.on) }}</p>
                  <p v-if="entry.cleaned" class="flex gap-2 text-toned">
                    <UIcon :name="entry.cleaned > 0 ? 'nucleo:trash' : 'nucleo:undo'" class="mt-0.5 size-4 shrink-0 text-muted" />{{ t(entry.cleaned > 0 ? 'leftovers.removed' : 'leftovers.back', { n: Math.abs(entry.cleaned) }, Math.abs(entry.cleaned)) }}
                  </p>
                  <p v-if="entry.off.length" class="flex gap-2 text-toned"><UIcon name="nucleo:minus" class="mt-0.5 size-4 shrink-0 text-muted" /><span class="sr-only">{{ t('history.off') }}</span>{{ names(entry.off) }}</p>
                </div>
                <span v-if="entry.build" class="text-xs text-muted">{{ t('game.version', { build: entry.build }) }}</span>
              </li>
            </ol>
            <UEmpty v-else-if="history" icon="nucleo:history" :title="t('history.emptyTitle')" :description="t('history.emptyText')" />
          </section>
        </GameGate>
      </div>
    </template>
  </UDashboardPanel>
</template>
