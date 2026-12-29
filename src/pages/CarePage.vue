<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import CrashView from '@/components/care/CrashView.vue'
import PcView from '@/components/care/PcView.vue'
import SavesView from '@/components/care/SavesView.vue'
import GameGate from '@/components/GameGate.vue'
import LockNotice from '@/components/LockNotice.vue'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const views = computed(() => [
  { label: t('care.viewPc'), value: 'pc' },
  { label: t('care.viewCrashes'), value: 'crashes' },
  { label: t('care.viewSaves'), value: 'saves' },
])
const view = computed({
  get: () => (views.value.some((one) => one.value === route.query.view) ? String(route.query.view) : 'pc'),
  set: (value) => void router.replace({ query: { view: value } }),
})
</script>

<template>
  <UDashboardPanel id="care">
    <template #header><UDashboardNavbar :title="t('nav.care')" /></template>
    <template #body>
      <div class="mx-auto w-full max-w-3xl space-y-6" data-testid="care-page">
        <UTabs v-model="view" :items="views" :content="false" class="w-full max-w-md" />
        <PcView v-if="view === 'pc'" />
        <GameGate v-else>
          <LockNotice v-if="view === 'saves'" />
          <CrashView v-if="view === 'crashes'" />
          <SavesView v-else />
        </GameGate>
      </div>
    </template>
  </UDashboardPanel>
</template>
