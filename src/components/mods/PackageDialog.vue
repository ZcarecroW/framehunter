<script setup lang="ts">
// What was found in a download, before anything is taken over.
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { PackageView } from '@/bindings/PackageView'
import type { Refusal } from '@/bindings/Refusal'
import ModHints from '@/components/mods/ModHints.vue'
import { useErrorToast } from '@/composables/useErrorToast'
import { useWords } from '@/composables/useWords'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'

const props = defineProps<{ view: PackageView }>()
/** `true` = something was added. */
const emit = defineEmits<{ close: [boolean] }>()
const { t } = useI18n()
const { bytes } = useWords()
const store = useHunterStore()
const showError = useErrorToast()
const { busy, run } = useWork()

const chosen = ref(new Set(props.view.found.flatMap((one, i) => (one.otherGame ? [] : [i]))))
const switchOn = ref(true)
const list = computed(() => [...chosen.value].sort((a, b) => a - b))

function toggle(i: number, on: boolean | 'indeterminate') {
  const next = new Set(chosen.value)
  if (on === true) next.add(i)
  else next.delete(i)
  chosen.value = next
}
const why = (reason: Refusal) => (typeof reason === 'string' ? t(`mods.refused.${reason}`) : t('mods.refused.damaged', { reason: reason.damaged }))

async function add() {
  if (await run('add', () => api.addMods(list.value, switchOn.value && !store.locked))) emit('close', true)
}
async function cancel() {
  await api.closePackage().catch(showError)
  emit('close', false)
}
</script>

<template>
  <UModal :title="t('mods.packageTitle')" :description="t('mods.packageText')" :dismissible="busy === null" :ui="{ content: 'max-w-2xl' }" @update:open="cancel">
    <template #body>
      <div class="space-y-5" data-testid="package">
        <ul v-if="view.found.length" class="divide-y divide-default border-y border-default">
          <li v-for="(one, i) in view.found" :key="i" class="flex gap-3 py-3">
            <UCheckbox :model-value="chosen.has(i)" :aria-label="one.name" class="mt-0.5" @update:model-value="toggle(i, $event)" />
            <div class="min-w-0 flex-1 space-y-1.5">
              <p class="flex flex-wrap items-baseline gap-x-3">
                <span class="font-medium text-highlighted">{{ one.name }}</span>
                <span class="text-xs text-muted">{{ [one.about.version, t(`mods.kind.${one.kind}`), bytes(one.bytes)].filter(Boolean).join(' · ') }}</span>
              </p>
              <p v-if="one.about.text" class="text-sm wrap-anywhere text-muted">{{ one.about.text }}</p>
              <p v-if="one.about.data.length" class="text-sm text-toned">{{ t('mods.changesData', { kinds: one.about.data.join(', ') }) }}</p>
              <ModHints :about="one.about" />
              <p v-if="one.otherGame" class="flex gap-1.5 text-sm text-warning"><UIcon name="nucleo:triangle-warning" class="mt-0.5 size-4 shrink-0" />{{ t('mods.otherGame') }}</p>
              <p v-if="one.renamedFrom" class="flex gap-1.5 text-sm text-toned"><UIcon name="nucleo:circle-info" class="mt-0.5 size-4 shrink-0 text-muted" />{{ t('mods.renamed', { name: one.renamedFrom }) }}</p>
              <p v-if="one.about.needs.length" class="text-sm text-toned">{{ t('mods.needs', { names: one.about.needs.join(', ') }) }}</p>
            </div>
          </li>
        </ul>
        <UEmpty v-else icon="nucleo:box" :title="t('mods.nothingFound')" :description="t('mods.nothingFoundText')" />

        <section v-if="view.refused.length" class="space-y-2">
          <h3 class="text-sm font-medium text-highlighted">{{ t('mods.refusedTitle') }}</h3>
          <ul class="space-y-1.5 text-sm">
            <li v-for="(one, i) in view.refused" :key="i" class="flex gap-2">
              <UIcon name="nucleo:circle-warning" class="mt-0.5 size-4 shrink-0 text-warning" />
              <span><span class="font-mono text-xs wrap-anywhere text-highlighted">{{ one.file }}</span> – {{ why(one.why) }}</span>
            </li>
          </ul>
        </section>

        <p v-if="view.found.some((one) => one.kind === 'sdk')" class="text-xs text-muted">{{ t('mods.hintNote') }}</p>
      </div>
    </template>
    <template #footer>
      <USwitch v-if="view.found.length" v-model="switchOn" :disabled="store.locked" :label="t('mods.switchOnAtOnce')" class="flex-1" />
      <UButton color="neutral" variant="outline" class="ml-auto" :disabled="busy !== null" @click="cancel">{{ t(view.found.length ? 'confirm.cancel' : 'common.close') }}</UButton>
      <UButton v-if="view.found.length" :disabled="!list.length" :loading="busy === 'add'" data-testid="package-add" @click="add">{{ t('mods.add', { n: list.length }, list.length) }}</UButton>
    </template>
  </UModal>
</template>
