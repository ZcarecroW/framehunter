<script setup lang="ts">
// My setup as a line of text - and somebody else's, shown completely before anything is switched on.
import { computed, onMounted, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { SharedSetup } from '@/bindings/SharedSetup'
import { useCopy } from '@/composables/useCopy'
import { useErrorText } from '@/composables/useErrorToast'
import { useWords } from '@/composables/useWords'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'

const emit = defineEmits<{ close: [] }>()
const { t } = useI18n()
const { say, choiceName } = useWords()
const store = useHunterStore()
const explain = useErrorText()
const { busy, run } = useWork()

const mine = ref('')
const { copied, copy } = useCopy()
const theirs = ref('')
const setup = shallowRef<SharedSetup | null>(null)
const problem = ref<string | null>(null)

onMounted(async () => {
  mine.value = (await run('mine', api.shareCode)) ?? ''
})

async function read() {
  problem.value = null
  setup.value = null
  if (!theirs.value.trim()) return
  try {
    setup.value = await api.readCode(theirs.value)
  } catch (error) {
    problem.value = explain(error).kind === 'invalidInput' ? t('share.broken') : explain(error).title
  }
}
const rows = computed(() =>
  (setup.value?.choices ?? []).flatMap((choice) => {
    const tweak = store.tweak(choice.tweak)
    return tweak ? [{ id: tweak.id, name: say(tweak.name), value: choiceName(tweak, choice), fits: store.entry(tweak.id)?.hurdle === null }] : []
  }),
)

async function apply() {
  const fitting = new Set(rows.value.filter((row) => row.fits).map((row) => row.id))
  const choices = (setup.value?.choices ?? []).filter((choice) => fitting.has(choice.tweak))
  if (await run('apply', () => store.change(choices, []))) emit('close')
}
</script>

<template>
  <UModal :title="t('share.title')" :description="t('share.text')" @update:open="emit('close')">
    <template #body>
      <div class="space-y-6">
        <p v-if="!store.onCount" class="text-sm text-toned">{{ t('share.nothing') }}</p>
        <UFormField v-else :label="t('share.mine')" :help="t('share.mineHelp')">
          <div class="flex items-start gap-2">
            <UTextarea :model-value="mine" readonly autoresize :rows="2" class="flex-1 font-mono" :ui="{ base: 'text-xs' }" />
            <UButton color="neutral" variant="outline" :icon="copied ? 'nucleo:clipboard-check' : 'nucleo:copy'" :disabled="!mine" @click="copy(mine)">
              {{ copied ? t('common.copied') : t('common.copy') }}
            </UButton>
          </div>
        </UFormField>
        <UFormField :label="t('share.theirs')" :error="problem ?? undefined">
          <UTextarea v-model="theirs" autoresize :rows="2" class="w-full font-mono" :ui="{ base: 'text-xs' }" :placeholder="t('share.placeholder')" @input="read" />
        </UFormField>
        <div v-if="setup" class="space-y-2 text-sm">
          <ul class="divide-y divide-default border-y border-default">
            <li v-for="row in rows" :key="row.id" class="flex justify-between gap-4 py-1.5" :class="!row.fits && 'text-muted'">
              <span>{{ row.name }}</span>
              <span class="text-toned">{{ row.fits ? row.value : t('share.doesNotFit') }}</span>
            </li>
          </ul>
          <p v-if="setup.unknown.length" class="text-muted">{{ t('share.unknown', { n: setup.unknown.length }, setup.unknown.length) }}</p>
        </div>
      </div>
    </template>
    <template #footer>
      <UButton color="neutral" variant="outline" class="ml-auto" @click="emit('close')">{{ t('common.close') }}</UButton>
      <UButton v-if="rows.some((row) => row.fits)" :disabled="store.locked" :loading="busy === 'apply'" @click="apply">{{ t('share.apply') }}</UButton>
    </template>
  </UModal>
</template>
