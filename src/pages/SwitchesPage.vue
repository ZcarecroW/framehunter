<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import type { Guide } from '@/bindings/Guide'
import GameGate from '@/components/GameGate.vue'
import LockNotice from '@/components/LockNotice.vue'
import AutopilotView from '@/components/switches/AutopilotView.vue'
import GuideRow from '@/components/switches/GuideRow.vue'
import ShareDialog from '@/components/switches/ShareDialog.vue'
import SwitchList from '@/components/switches/SwitchList.vue'
import { useErrorToast } from '@/composables/useErrorToast'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const store = useHunterStore()
const showError = useErrorToast()
const share = useOverlay().create(ShareDialog)

const views = computed(() => [
  { label: t('switches.viewAutopilot'), value: 'autopilot' },
  { label: t('switches.viewAll'), value: 'all' },
  { label: t('switches.viewOutside'), value: 'outside' },
])
const view = computed({
  get: () => (views.value.some((one) => one.value === route.query.view) ? String(route.query.view) : 'autopilot'),
  set: (value) => void router.replace({ query: { view: value } }),
})
/** NVIDIA steps are of no use on another card. The entries know which card this is. */
const isNvidia = computed(() => store.entry('nvidia-power')?.hurdle !== 'notForThisPc')
const guides = computed<Guide[]>(() => (store.catalogue?.guides ?? []).filter((guide) => !guide.needs.includes('nvidia') || isNvidia.value))

onMounted(() => store.refreshEntries().catch(showError))
</script>

<template>
  <UDashboardPanel id="switches">
    <template #header>
      <UDashboardNavbar :title="t('nav.switches')">
        <template #right>
          <UButton v-if="!store.missing" color="neutral" variant="ghost" icon="nucleo:share-right-2" @click="share.open()">{{ t('share.button') }}</UButton>
        </template>
      </UDashboardNavbar>
    </template>
    <template #body>
      <div class="mx-auto w-full max-w-4xl space-y-6" data-testid="switches-page">
        <GameGate>
          <UTabs v-model="view" :items="views" :content="false" class="w-full max-w-lg" />
          <LockNotice />
          <AutopilotView v-if="view === 'autopilot'" />
          <SwitchList v-else-if="view === 'all'" :outside="false" />
          <template v-else>
            <p class="max-w-prose text-sm text-muted">{{ t('switches.outsideText') }}</p>
            <SwitchList :outside="true" />
            <section class="space-y-3">
              <div class="space-y-0.5">
                <h2 class="heading">{{ t('guides.title') }}</h2>
                <p class="max-w-prose text-sm text-muted">{{ t('guides.text') }}</p>
              </div>
              <div class="surface divide-y divide-default overflow-hidden"><GuideRow v-for="guide in guides" :key="guide.id" :guide="guide" /></div>
            </section>
          </template>
        </GameGate>
      </div>
    </template>
  </UDashboardPanel>
</template>
