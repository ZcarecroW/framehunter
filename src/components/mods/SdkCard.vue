<script setup lang="ts">
// The Python SDK: only from its official release, checked, and removable without a trace.
import { computed, onMounted, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Progress } from '@/bindings/Progress'
import type { SdkRelease } from '@/bindings/SdkRelease'
import type { SdkState } from '@/bindings/SdkState'
import ExternalLink from '@/components/ExternalLink.vue'
import { useConfirm } from '@/composables/useConfirm'
import { useUiHold } from '@/composables/useUiHold'
import { useWords } from '@/composables/useWords'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'

const props = defineProps<{ state: SdkState }>()
const emit = defineEmits<{ changed: [] }>()
const { t } = useI18n()
const { bytes, date } = useWords()
const store = useHunterStore()
const confirm = useConfirm()
const { busy, run } = useWork()
const release = shallowRef<SdkRelease | null>(null)
const progress = ref<Progress | null>(null)
useUiHold(() => busy.value === 'install')

onMounted(async () => {
  release.value = await api.sdkRelease().catch(() => null)
})
/** `0.3 (77ec7de7)` belongs to release 0.3. */
const newer = computed(() => release.value !== null && props.state.version !== null && props.state.version.split(' ')[0] !== release.value.version)
const text = computed(() => {
  if (props.state.otherLoader) return t('sdk.otherLoader')
  if (!props.state.installed) return t('sdk.text')
  if (!props.state.complete) return t('sdk.incomplete')
  return t(props.state.ours ? 'sdk.installedText' : 'sdk.byHand')
})

async function install() {
  const size = release.value ? bytes(release.value.bytes) : ''
  const yes = await confirm({ title: t('sdk.installTitle'), description: t('sdk.installText', { size }), confirmLabel: t('sdk.installOk') })
  if (!yes) return
  progress.value = { done: 0, total: null }
  await run('install', () => api.installSdk((next) => (progress.value = next)))
  progress.value = null
  emit('changed')
}
async function remove() {
  if (!(await confirm({ title: t('sdk.removeTitle'), description: t('sdk.removeText'), confirmLabel: t('common.remove') }))) return
  await run('remove', api.removeSdk)
  emit('changed')
}
</script>

<template>
  <section class="surface flex flex-wrap items-center gap-4 p-5" data-testid="sdk-card">
    <UIcon name="nucleo:code" class="size-6 shrink-0 text-muted" />
    <div class="min-w-0 flex-1 basis-72 space-y-1">
      <h2 class="heading">{{ t('sdk.title') }}<span v-if="state.version" class="ml-2 text-sm font-normal text-muted">{{ state.version }}</span></h2>
      <p class="max-w-prose text-sm text-muted">{{ text }}</p>
      <p v-if="!state.runtime" class="flex gap-1.5 text-sm text-toned">
        <UIcon name="nucleo:circle-warning" class="mt-0.5 size-4 shrink-0 text-warning" />
        <span>{{ t('sdk.runtime') }} <ExternalLink url="https://aka.ms/vs/17/release/vc_redist.x64.exe">{{ t('sdk.runtimeLink') }}</ExternalLink></span>
      </p>
      <p v-if="release && !state.installed" class="text-xs"><ExternalLink :url="release.page">{{ t('sdk.source', { version: release.version, date: date(Date.parse(release.date) / 1000, false) }) }}</ExternalLink></p>
      <UProgress v-if="progress" :model-value="progress.total ? (progress.done / progress.total) * 100 : null" class="max-w-sm" :aria-label="t('sdk.loading')" />
    </div>
    <div class="flex gap-2">
      <UButton
        v-if="!state.installed || newer || !state.complete"
        :disabled="store.locked || state.otherLoader || !release"
        :loading="busy === 'install'"
        :color="state.installed ? 'neutral' : 'primary'"
        :variant="state.installed ? 'outline' : 'soft'"
        icon="nucleo:download"
        data-testid="sdk-install"
        @click="install"
      >
        {{ t(newer ? 'sdk.update' : state.installed ? 'sdk.repair' : 'sdk.install') }}
      </UButton>
      <UButton v-if="state.ours" color="neutral" variant="ghost" :disabled="store.locked" :loading="busy === 'remove'" @click="remove">{{ t('common.remove') }}</UButton>
    </div>
  </section>
</template>
