<script setup lang="ts">
import { computed, onMounted, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Recording } from '@/bindings/Recording'
import GameGate from '@/components/GameGate.vue'
import GlanceCard from '@/components/play/GlanceCard.vue'
import NoticeList from '@/components/play/NoticeList.vue'
import PlayCard from '@/components/play/PlayCard.vue'
import { useErrorToast } from '@/composables/useErrorToast'
import { useWords } from '@/composables/useWords'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const { number, date } = useWords()
const store = useHunterStore()
const showError = useErrorToast()

const goal = computed(() => store.settings?.goal ?? 'smooth')
/** The newest recording; `undefined` = not looked up yet. */
const last = shallowRef<Recording | null | undefined>(undefined)
onMounted(async () => {
  store.refreshEntries().catch(showError)
  last.value = (await api.recordings().catch(() => []))[0] ?? null
})
</script>

<template>
  <UDashboardPanel id="home">
    <template #header><UDashboardNavbar :title="t('nav.home')" /></template>
    <template #body>
      <div class="mx-auto w-full max-w-3xl space-y-8" data-testid="home-page">
        <GameGate>
          <PlayCard />
          <div class="grid gap-4 md:grid-cols-2">
            <GlanceCard
              v-if="store.onCount"
              icon="nucleo:sliders-3"
              :title="t('home.optimizations')"
              :value="t('home.on', { n: store.onCount }, store.onCount)"
              :text="t('home.goal', { goal: t(`goals.${goal}.name`) })"
              :action="{ label: t('home.look'), to: '/switches' }"
              data-testid="to-autopilot"
            />
            <GlanceCard
              v-else
              icon="nucleo:sliders-3"
              :title="t('home.optimizations')"
              :text="t('home.optimizationsText')"
              :action="{ label: t('home.suggestions'), to: '/switches', color: 'primary', variant: 'soft' }"
              data-testid="to-autopilot"
            />
            <GlanceCard
              v-if="last"
              icon="nucleo:chart-activity-2"
              :title="t('home.stutters')"
              :value="t('home.hitches', { n: number(last.analysis.stats.hitchesPerMinute, 1) })"
              :text="[t('home.fps', { n: number(last.analysis.stats.fps) }), last.note, date(last.id, false)].filter(Boolean).join(' · ')"
              :action="{ label: t('home.evaluate'), to: `/stutters/${last.id}` }"
              data-testid="to-stutters"
            />
            <GlanceCard
              v-else-if="last === null"
              icon="nucleo:chart-activity-2"
              :title="t('home.stutters')"
              :text="t('home.stuttersText')"
              :action="{ label: t('home.record'), to: '/stutters' }"
              data-testid="to-stutters"
            />
            <USkeleton v-else class="h-full min-h-32 rounded-xl" />
          </div>
          <NoticeList />
        </GameGate>
      </div>
    </template>
  </UDashboardPanel>
</template>
