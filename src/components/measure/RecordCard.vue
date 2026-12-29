<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { RecordAccess } from '@/bindings/RecordAccess'
import type { RunningRecording } from '@/bindings/RunningRecording'
import { useConfirm } from '@/composables/useConfirm'
import { useUiHold } from '@/composables/useUiHold'
import { useWords } from '@/composables/useWords'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'

const emit = defineEmits<{ finished: [id: number] }>()
const { t } = useI18n()
const { duration } = useWords()
const confirm = useConfirm()
const { busy, run } = useWork()

const access = ref<RecordAccess | null>(null)
const running = ref<RunningRecording | null>(null)
const note = ref('')
useUiHold(() => note.value !== '')

const refresh = async () => (running.value = await api.runningRecording().catch(() => null))
onMounted(async () => {
  await refresh()
  access.value = await api.recordAccess().catch(() => null)
})
watch(
  () => running.value !== null,
  (records, _, onCleanup) => {
    if (!records) return
    const timer = setInterval(refresh, 1000)
    onCleanup(() => clearInterval(timer))
  },
)
defineExpose({ refresh })

async function start() {
  await run('start', () => api.startRecording(note.value.trim() || null))
  note.value = ''
  await refresh()
}
async function stop() {
  const recording = await run('stop', api.finishRecording)
  await refresh()
  if (recording) emit('finished', recording.id)
}
async function allow() {
  const yes = await confirm({ title: t('record.allowTitle'), description: t('record.allowText'), confirmLabel: t('record.allowOk') })
  if (yes) access.value = (await run('allow', () => api.setRecordAccess(true))) ?? access.value
}
const hint = computed(() => {
  if (running.value) return t(running.value.canStop ? 'record.runningText' : 'record.runningLocked')
  return t(access.value === 'ready' ? 'record.readyText' : 'record.askText')
})
</script>

<template>
  <section class="surface" data-testid="record-card">
    <div class="flex flex-wrap items-center gap-4 p-5">
      <div class="min-w-0 flex-1 basis-72 space-y-1">
        <h2 class="heading flex items-center gap-2">
          <span v-if="running" class="size-2.5 rounded-full bg-(--ui-error) motion-safe:animate-pulse" aria-hidden="true" />
          {{ running ? t('record.running', { time: duration(running.seconds) }) : t('record.title') }}
        </h2>
        <p class="max-w-prose text-sm text-muted">{{ hint }}</p>
      </div>
      <UButton v-if="running?.canStop" icon="nucleo:media-stop" :loading="busy === 'stop'" data-testid="record-stop" @click="stop">{{ t('record.stop') }}</UButton>
      <form v-else-if="!running" class="flex flex-wrap items-center gap-2" @submit.prevent="start">
        <UInput v-model="note" :placeholder="t('record.note')" :aria-label="t('record.note')" maxlength="80" class="w-52" />
        <UButton type="submit" icon="nucleo:media-record" :loading="busy === 'start'" data-testid="record-start">{{ t('record.start') }}</UButton>
      </form>
    </div>
    <div v-if="access && access !== 'ready' && !running" class="flex flex-wrap items-center gap-3 border-t border-default px-5 py-3 text-sm">
      <p class="min-w-0 flex-1 basis-72 text-muted">{{ t(access === 'ask' ? 'record.allowHint' : 'record.signInHint') }}</p>
      <UButton v-if="access === 'ask'" size="sm" color="neutral" variant="outline" icon="nucleo:shield-check" :loading="busy === 'allow'" @click="allow">{{ t('record.allow') }}</UButton>
    </div>
  </section>
</template>
