<script setup lang="ts">
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { onBeforeUnmount, onMounted, shallowRef, useTemplateRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import type { Recording } from '@/bindings/Recording'
import type { RecordingDone } from '@/bindings/RecordingDone'
import ComparePanel from '@/components/measure/ComparePanel.vue'
import RecordCard from '@/components/measure/RecordCard.vue'
import { useErrorToast } from '@/composables/useErrorToast'
import { useWords } from '@/composables/useWords'
import { api } from '@/lib/ipc'

const { t } = useI18n()
const { number, date, duration } = useWords()
const router = useRouter()
const showError = useErrorToast()
const recordings = shallowRef<Recording[] | null>(null)
const card = useTemplateRef('card')

const load = async () => (recordings.value = await api.recordings().catch((error) => (showError(error), [])))
const show = (id: number) => router.push(`/stutters/${id}`)

let unlisten: UnlistenFn | undefined
onMounted(async () => {
  await load()
  // It ended by itself, together with the game
  unlisten = await listen<RecordingDone>('app://recording', async ({ payload }) => {
    await card.value?.refresh()
    await load()
    if (payload.id !== null) await show(payload.id)
    else showError(payload.error)
  }).catch(() => undefined)
})
onBeforeUnmount(() => unlisten?.())
</script>

<template>
  <UDashboardPanel id="stutters">
    <template #header><UDashboardNavbar :title="t('nav.stutters')" /></template>
    <template #body>
      <div class="mx-auto w-full max-w-4xl space-y-8" data-testid="stutters-page">
        <p class="max-w-prose text-muted">{{ t('stutters.intro') }}</p>
        <RecordCard ref="card" @finished="show" />

        <section class="space-y-3">
          <h2 class="heading">{{ t('stutters.recordings') }}</h2>
          <ul v-if="recordings?.length" class="surface divide-y divide-default overflow-hidden">
            <li v-for="one in recordings" :key="one.id">
              <RouterLink
                :to="`/stutters/${one.id}`"
                class="flex flex-wrap items-center gap-x-6 gap-y-1 px-5 py-3 hover:bg-elevated focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-primary"
              >
                <span class="min-w-0 flex-1 basis-56">
                  <span class="block font-medium text-highlighted">{{ one.note ?? t('stutters.unnamed') }}</span>
                  <span class="block text-sm text-muted">{{ date(one.id) }} · {{ duration(one.analysis.stats.seconds) }}</span>
                </span>
                <span class="text-sm text-toned">{{ t('measure.fps', { n: number(one.analysis.stats.fps) }) }}</span>
                <span class="text-sm text-toned">{{ t('stutters.perMinute', { n: number(one.analysis.stats.hitchesPerMinute, 1) }) }}</span>
                <UIcon name="nucleo:chevron-right" class="size-4 text-muted" />
              </RouterLink>
            </li>
          </ul>
          <UEmpty v-else-if="recordings" icon="nucleo:chart-activity-2" :title="t('stutters.emptyTitle')" :description="t('stutters.emptyText')" />
        </section>

        <ComparePanel v-if="recordings && recordings.length > 1" :recordings="recordings" />
      </div>
    </template>
  </UDashboardPanel>
</template>
