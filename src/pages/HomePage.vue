<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import GameGate from '@/components/GameGate.vue'
import NoticeList from '@/components/play/NoticeList.vue'
import PlayCard from '@/components/play/PlayCard.vue'
import { useErrorToast } from '@/composables/useErrorToast'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const store = useHunterStore()
const showError = useErrorToast()

const goal = computed(() => store.settings?.goal ?? 'smooth')
onMounted(() => store.refreshEntries().catch(showError))
</script>

<template>
  <UDashboardPanel id="home">
    <template #header><UDashboardNavbar :title="t('nav.home')" /></template>
    <template #body>
      <div class="mx-auto w-full max-w-3xl space-y-8" data-testid="home-page">
        <GameGate>
          <PlayCard />
          <section class="surface flex flex-wrap items-center gap-4 p-5">
            <UIcon name="nucleo:sliders-3" class="size-6 shrink-0 text-muted" />
            <div class="min-w-0 flex-1 basis-64">
              <h2 class="heading">{{ t('home.autopilot') }}</h2>
              <p class="text-sm text-muted">
                {{ store.onCount ? t('home.autopilotOn', { n: store.onCount, goal: t(`goals.${goal}.name`) }, store.onCount) : t('home.autopilotOff') }}
              </p>
            </div>
            <UButton :color="store.onCount ? 'neutral' : 'primary'" :variant="store.onCount ? 'outline' : 'soft'" to="/switches" data-testid="to-autopilot">
              {{ t(store.onCount ? 'home.autopilotLook' : 'home.autopilotStart') }}
            </UButton>
          </section>
          <NoticeList />
        </GameGate>
      </div>
    </template>
  </UDashboardPanel>
</template>
