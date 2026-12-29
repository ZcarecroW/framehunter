<script setup lang="ts">
import { computed, onMounted, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import type { Cause } from '@/bindings/Cause'
import type { PcCheck } from '@/bindings/PcCheck'
import type { Recording } from '@/bindings/Recording'
import CauseList from '@/components/measure/CauseList.vue'
import FrameChart from '@/components/measure/FrameChart.vue'
import StatTiles from '@/components/measure/StatTiles.vue'
import { useConfirm } from '@/composables/useConfirm'
import { useWords } from '@/composables/useWords'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const { say, number, date, duration } = useWords()
const route = useRoute()
const router = useRouter()
const store = useHunterStore()
const confirm = useConfirm()
const { busy, run } = useWork()

const recording = shallowRef<Recording | null>(null)
const pc = shallowRef<PcCheck | null>(null)
const cause = ref<Cause | null>(null)
const analysis = computed(() => recording.value?.analysis)
const on = computed(() => (recording.value?.switches ?? []).flatMap((id) => store.tweak(id) ?? []).map((tweak) => say(tweak.name)).join(', '))
const limitChoice = computed(() => (analysis.value?.limit == null ? null : { tweak: 'frame-limit', variant: 'own', value: analysis.value.limit }))
const limitIsSet = computed(() => limitChoice.value !== null && store.entry('frame-limit')?.chosen?.value === limitChoice.value.value)

onMounted(async () => {
  const all = await run('load', api.recordings)
  recording.value = all?.find((one) => one.id === Number(route.params.id)) ?? null
  if (!recording.value) return void router.replace('/stutters')
  pc.value = await api.pcCheck().catch(() => null)
  await store.refreshEntries().catch(() => undefined)
})

async function rename(event: Event) {
  const note = (event.target as HTMLInputElement).value.trim() || null
  const id = recording.value!.id
  if (note === recording.value!.note) return
  await run('note', () => api.noteRecording(id, note))
  recording.value = { ...recording.value!, note }
}
async function remove() {
  if (!(await confirm({ title: t('stutters.removeTitle'), description: t('stutters.removeText'), confirmLabel: t('common.remove'), danger: true }))) return
  await run('remove', () => api.removeRecording(recording.value!.id))
  await router.replace('/stutters')
}
const setLimit = () => limitChoice.value && run('limit', () => store.change([limitChoice.value!], []))
</script>

<template>
  <UDashboardPanel id="recording">
    <template #header>
      <UDashboardNavbar :title="t('nav.stutters')">
        <template #leading><UButton color="neutral" variant="ghost" icon="nucleo:arrow-left" to="/stutters" :aria-label="t('common.back')" /></template>
        <template #right><UButton v-if="recording" color="neutral" variant="ghost" icon="nucleo:trash" :aria-label="t('common.remove')" @click="remove" /></template>
      </UDashboardNavbar>
    </template>
    <template #body>
      <div v-if="recording && analysis" class="mx-auto w-full max-w-5xl space-y-8" data-testid="recording-page">
        <div class="flex flex-wrap items-center gap-x-6 gap-y-2">
          <UInput :default-value="recording.note ?? ''" :placeholder="t('stutters.unnamed')" :aria-label="t('record.note')" maxlength="80" class="w-72" size="lg" @change="rename" />
          <p class="text-sm text-muted">{{ date(recording.id) }}<template v-if="recording.build"> · {{ t('game.version', { build: recording.build }) }}</template></p>
        </div>

        <StatTiles :stats="analysis.stats" />

        <UAlert
          v-if="analysis.limit !== null"
          color="info"
          variant="subtle"
          icon="nucleo:lightbulb"
          :title="t('measure.limitTitle', { n: analysis.limit })"
          :description="t(limitIsSet ? 'measure.limitDone' : 'measure.limitText', { n: analysis.limit })"
          :actions="limitIsSet ? [] : [{ label: t('measure.limitAction', { n: analysis.limit }), color: 'neutral', variant: 'outline', loading: busy === 'limit', disabled: store.locked, onClick: () => void setLimit() }]"
        />

        <section class="space-y-3">
          <h2 class="heading">{{ t('measure.curve') }}</h2>
          <div class="surface p-5"><FrameChart :analysis="analysis" :hertz="pc?.pc.screen?.hertz ?? 60" :cause="cause" /></div>
        </section>

        <section v-if="analysis.hitches.length" class="space-y-3">
          <div class="space-y-0.5">
            <h2 class="heading">{{ t('measure.causes') }}</h2>
            <p class="max-w-prose text-sm text-muted">{{ t(analysis.shadersKnown ? 'measure.causesExact' : 'measure.causesGuess') }}</p>
          </div>
          <CauseList v-model:cause="cause" :analysis="analysis" />
        </section>
        <UEmpty v-else icon="nucleo:circle-check" :title="t('measure.noHitchesTitle')" :description="t('measure.noHitchesText')" />

        <UCollapsible v-if="analysis.hitches.length" class="space-y-3">
          <UButton color="neutral" variant="ghost" trailing-icon="nucleo:chevron-down">{{ t('measure.table', { n: analysis.hitches.length }, analysis.hitches.length) }}</UButton>
          <template #content>
            <div class="surface max-h-96 overflow-y-auto">
              <table class="selectable w-full text-left text-sm">
                <thead class="level-raised sticky top-0 text-xs text-muted">
                  <tr>
                    <th class="px-5 py-2 font-medium">{{ t('measure.at') }}</th>
                    <th class="px-5 py-2 text-right font-medium">{{ t('measure.stood') }}</th>
                    <th class="px-5 py-2 font-medium">{{ t('measure.cause') }}</th>
                  </tr>
                </thead>
                <tbody class="divide-y divide-default tabular-nums">
                  <tr v-for="(hitch, i) in analysis.hitches" :key="i">
                    <td class="px-5 py-1.5">{{ duration(hitch.at) }}</td>
                    <td class="px-5 py-1.5 text-right">{{ t('measure.ms', { n: number(hitch.ms) }) }}</td>
                    <td class="px-5 py-1.5">{{ t(`cause.${hitch.cause}.name`) }}<template v-if="hitch.program"> ({{ hitch.program }})</template></td>
                  </tr>
                </tbody>
              </table>
            </div>
          </template>
        </UCollapsible>

        <p class="text-sm text-muted">{{ on ? t('stutters.switchesOn', { names: on }) : t('stutters.switchesNone') }}</p>
      </div>
    </template>
  </UDashboardPanel>
</template>
