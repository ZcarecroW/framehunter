<script setup lang="ts">
import { onMounted, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AppInfo } from '@/bindings/AppInfo'
import { useErrorToast } from '@/composables/useErrorToast'
import { useUiHold } from '@/composables/useUiHold'
import { api } from '@/lib/ipc'

const { t } = useI18n()
const showError = useErrorToast()

const info = shallowRef<AppInfo | null>(null)
const running = ref(false)
const done = ref(0)
const total = ref(0)
const elapsed = ref<number | null>(null)
// This page shows the job's progress: do not unload it while minimized.
useUiHold(() => running.value)

onMounted(async () => {
  try {
    info.value = await api.appInfo()
  } catch (error) {
    showError(error)
  }
})

async function startJob() {
  running.value = true
  elapsed.value = null
  try {
    await api.runDemoJob(50, (event) => {
      if (event.event === 'started') total.value = event.data.total
      if (event.event === 'progress') done.value = event.data.done
      if (event.event === 'finished') elapsed.value = event.data.elapsedMs
    })
  } catch (error) {
    showError(error)
  } finally {
    running.value = false
  }
}
</script>

<template>
  <UDashboardPanel id="home">
    <template #header>
      <UDashboardNavbar :title="t('home.title')" />
    </template>

    <template #body>
      <div class="mx-auto grid w-full max-w-4xl gap-5 lg:grid-cols-2" data-testid="home-page">
        <p class="text-muted lg:col-span-2">{{ t('home.intro') }}</p>

        <section class="surface space-y-4 p-5">
          <h2 class="heading">{{ t('home.systemInfo') }}</h2>
          <dl v-if="info" data-testid="system-info" class="selectable grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
            <dt class="text-muted">App</dt>
            <dd>{{ info.name }} {{ info.version }}</dd>
            <dt class="text-muted">Tauri</dt>
            <dd>{{ info.tauriVersion }}</dd>
            <dt class="text-muted">OS</dt>
            <dd>{{ info.os }} / {{ info.arch }}</dd>
          </dl>
          <USkeleton v-else class="h-16 w-full" />
        </section>

        <section class="surface space-y-4 p-5">
          <h2 class="heading">{{ t('home.demoJob') }}</h2>
          <div class="space-y-3">
            <p class="text-sm text-muted">{{ t('home.demoJobHint') }}</p>
            <UProgress :model-value="total ? (done / total) * 100 : 0" />
            <div class="flex items-center gap-3">
              <UButton icon="nucleo:media-play" :loading="running" data-testid="start-job" @click="startJob">
                {{ running ? t('home.running') : t('home.start') }}
              </UButton>
              <span v-if="elapsed !== null" data-testid="job-finished" class="text-sm text-muted">
                {{ t('home.finished', { ms: elapsed }) }}
              </span>
            </div>
          </div>
        </section>
      </div>
    </template>
  </UDashboardPanel>
</template>
