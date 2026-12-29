<script setup lang="ts">
// Lines that ready-made packages have left in the configuration files, sorted by what they are worth in this game.
import { computed, onMounted, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Cleaning } from '@/bindings/Cleaning'
import type { JudgedLine } from '@/bindings/JudgedLine'
import type { Leftovers } from '@/bindings/Leftovers'
import type { LineVerdict } from '@/bindings/LineVerdict'
import { useWords } from '@/composables/useWords'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'
import { fileNames } from '@/lib/steps'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const { date } = useWords()
const store = useHunterStore()
const toast = useToast()
const { busy, run } = useWork()

/** The first three do nothing at all, so they are suggested. */
const ORDER: LineVerdict[] = ['unknown', 'overruled', 'sameAsGame', 'works', 'cannotTell']
const leftovers = shallowRef<Leftovers | null>(null)
const chosen = ref(new Set<LineVerdict>(['unknown', 'overruled', 'sameAsGame']))
const opened = ref<LineVerdict | null>(null)

const load = async () => (leftovers.value = (await run('load', api.leftovers)) ?? leftovers.value)
onMounted(load)

const groups = computed(() =>
  ORDER.map((id) => ({ id, lines: leftovers.value?.lines.filter((line) => line.verdict === id) ?? [] })).filter((group) => group.lines.length),
)
const picked = computed(() => leftovers.value?.lines.filter((line) => chosen.value.has(line.verdict)) ?? [])
const cleanings = computed(() => [...(leftovers.value?.cleanings ?? [])].reverse())
const text = (line: JudgedLine) => `${fileNames[line.file]} [${line.section}] ${line.name}=${line.value}`

function toggle(id: LineVerdict, on: boolean | 'indeterminate') {
  const next = new Set(chosen.value)
  if (on === true) next.add(id)
  else next.delete(id)
  chosen.value = next
}
async function remove() {
  const lines = picked.value.map(({ file, line, section, name, value }) => ({ file, line, section, name, value }))
  const done = await run('remove', async () => (await api.cleanLines(lines), true))
  if (done) toast.add({ title: t('leftovers.removed', { n: lines.length }, lines.length), color: 'success', icon: 'nucleo:circle-check' })
  await load()
}
async function putBack(cleaning: Cleaning) {
  const done = await run(`back-${cleaning.id}`, async () => (await api.undoCleaning(cleaning.id), true))
  if (done) toast.add({ title: t('leftovers.back', { n: cleaning.lines }, cleaning.lines), color: 'success', icon: 'nucleo:circle-check' })
  await load()
}
</script>

<template>
  <section class="space-y-3" data-testid="leftovers">
    <div class="space-y-0.5">
      <h2 class="heading">{{ t('leftovers.title') }}</h2>
      <p v-if="groups.length" class="max-w-prose text-sm text-muted">{{ t('leftovers.intro') }}</p>
    </div>
    <USkeleton v-if="!leftovers && busy === 'load'" class="h-14 w-full" role="status" :aria-label="t('leftovers.loading')" />

    <p v-if="leftovers && !groups.length" class="flex gap-2 text-sm text-toned">
      <UIcon name="nucleo:circle-check" class="mt-0.5 size-4 shrink-0 text-success" />{{ t('leftovers.none') }}
    </p>
    <div v-if="groups.length" class="surface divide-y divide-default overflow-hidden">
      <div v-for="group in groups" :key="group.id" :data-testid="`leftovers-${group.id}`">
        <div class="flex items-center gap-4 px-5 py-3">
          <UCheckbox
            :model-value="chosen.has(group.id)"
            :label="t(`leftovers.verdict.${group.id}.title`)"
            :description="t(`leftovers.verdict.${group.id}.text`)"
            class="min-w-0 flex-1"
            @update:model-value="toggle(group.id, $event)"
          />
          <UButton
            color="neutral"
            variant="ghost"
            :trailing-icon="opened === group.id ? 'nucleo:chevron-up' : 'nucleo:chevron-down'"
            :aria-expanded="opened === group.id"
            :aria-label="t('leftovers.showOf', { n: group.lines.length, name: t(`leftovers.verdict.${group.id}.title`) }, group.lines.length)"
            @click="opened = opened === group.id ? null : group.id"
          >
            {{ t('leftovers.count', { n: group.lines.length }, group.lines.length) }}
          </UButton>
        </div>
        <div
          v-if="opened === group.id"
          tabindex="0"
          role="region"
          :aria-label="t(`leftovers.verdict.${group.id}.title`)"
          class="selectable max-h-64 overflow-auto border-t border-default px-5 py-3 pl-13 font-mono text-xs text-toned focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-primary"
        >
          <p v-for="line in group.lines" :key="`${line.file}-${line.line}`" class="wrap-anywhere">{{ text(line) }}</p>
        </div>
      </div>
      <div class="flex flex-wrap items-center justify-end gap-3 px-5 py-3">
        <UButton icon="nucleo:trash" :disabled="!picked.length || store.locked" :loading="busy === 'remove'" data-testid="leftovers-remove" @click="remove">
          {{ t('leftovers.remove', { n: picked.length }, picked.length) }}
        </UButton>
      </div>
    </div>

    <ul v-if="cleanings.length" class="surface divide-y divide-default text-sm">
      <li v-for="cleaning in cleanings" :key="cleaning.id" class="flex flex-wrap items-center gap-x-4 gap-y-2 px-5 py-2.5">
        <span class="min-w-0 flex-1 basis-56 text-toned">{{ t('leftovers.cleaned', { n: cleaning.lines, date: date(cleaning.id) }, cleaning.lines) }}</span>
        <UButton
          size="sm"
          color="neutral"
          variant="outline"
          icon="nucleo:undo"
          :disabled="store.locked"
          :loading="busy === `back-${cleaning.id}`"
          data-testid="leftovers-back"
          @click="putBack(cleaning)"
        >
          {{ t('leftovers.putBack') }}
        </UButton>
      </li>
    </ul>
  </section>
</template>
