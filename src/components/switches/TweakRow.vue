<script setup lang="ts">
import { computed, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Choice } from '@/bindings/Choice'
import type { Entry } from '@/bindings/Entry'
import type { Tweak } from '@/bindings/Tweak'
import GainMark from '@/components/GainMark.vue'
import TweakDetails from '@/components/switches/TweakDetails.vue'
import { useWords } from '@/composables/useWords'
import { useWork } from '@/composables/useWork'
import { useHunterStore } from '@/stores/hunter'

const props = defineProps<{ tweak: Tweak; entry: Entry }>()
const { t } = useI18n()
const { say, variantName, choiceName, level } = useWords()
const store = useHunterStore()
const toast = useToast()
const { busy, run } = useWork()
const open = ref(false)
const panel = useId()

const variants = computed(() => [...props.tweak.variants].sort((a, b) => a.visible - b.visible || a.gain - b.gain))
const single = computed(() => (variants.value.length === 1 ? variants.value[0]! : null))
const range = computed(() => single.value?.input ?? null)
const isOn = computed(() => props.entry.state !== null)
/** On, but the list has a newer version of this switch. */
const outdated = computed(() => isOn.value && props.entry.chosen === null)
const paused = computed(() => typeof props.entry.hurdle === 'object' && props.entry.hurdle !== null)
const blocked = computed(() => store.locked || busy.value !== null || (props.entry.hurdle !== null && !isOn.value))
/** The strongest one stands for the whole row. */
const best = computed(() => variants.value.reduce((a, b) => (b.gain > a.gain ? b : a)))
const shown = computed(() => variants.value.find((one) => one.id === props.entry.chosen?.variant) ?? best.value)

const wanted = ref(0)
watch(
  () => [props.entry.chosen?.value, range.value?.start] as const,
  ([value, start]) => (wanted.value = value ?? start ?? 0),
  { immediate: true },
)

const items = computed(() => [
  { label: t('switches.asInGame'), value: 'off' },
  ...(outdated.value ? [{ label: t('switches.olderVersion'), value: 'older', disabled: true }] : []),
  ...variants.value.map((variant) => ({ label: variantName(variant), value: variant.id })),
])
const picked = computed({
  get: () => props.entry.chosen?.variant ?? (outdated.value ? 'older' : 'off'),
  set: (id) => void set(id === 'off' ? null : { tweak: props.tweak.id, variant: id, value: null }),
})

const status = computed(() => {
  if (props.entry.state === 'lost') return t('switches.lost')
  if (props.entry.state === 'partly') return t('switches.partly')
  if (outdated.value) return t('switches.outdated')
  if (props.entry.hurdle === 'startGameFirst') return t('switches.startGameFirst')
  if (props.entry.hurdle === 'notForThisPc' && !isOn.value) return t('switches.notForThisPc')
  return null
})

/** `null` = off. */
async function set(choice: Choice | null) {
  const before = props.entry.chosen
  const apply = (next: Choice | null) => store.change(next ? [next] : [], next ? [] : [props.tweak.id])
  const done = await run('set', () => apply(choice))
  if (!done) return
  const foreign = done.steps.some((step) => step.kind === 'foreign')
  toast.add({
    title: t(choice ? 'switches.turnedOn' : 'switches.turnedOff', { name: say(props.tweak.name) }),
    description: foreign ? t('switches.foreignStays') : choice ? choiceName(props.tweak, choice) : undefined,
    icon: 'nucleo:circle-check',
    color: 'success',
    actions: [{ label: t('common.undo'), color: 'neutral', variant: 'outline', onClick: () => void run('set', () => apply(before)) }],
  })
}

const turn = (on: boolean) =>
  set(on ? { tweak: props.tweak.id, variant: single.value!.id, value: range.value ? wanted.value : null } : null)

/** The number counts when the user is done with it, not with every key. */
function numberDone() {
  if (isOn.value && props.entry.chosen?.value !== wanted.value) void turn(true)
}
</script>

<template>
  <!-- No UCollapsible: it makes the whole row its trigger, so that every click on the switch would open the row, too -->
  <div>
    <div class="flex items-center has-[[data-opens]:hover]:bg-elevated">
      <div class="relative flex min-w-0 flex-1 items-center gap-4 py-3.5 pl-5">
        <button
          type="button"
          data-opens
          class="absolute inset-0 focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-primary"
          :aria-expanded="open"
          :aria-controls="open ? panel : undefined"
          :aria-label="t('switches.details', { name: say(tweak.name) })"
          :data-testid="`row-${tweak.id}`"
          @click="open = !open"
        />
        <UIcon
          name="nucleo:chevron-right"
          class="pointer-events-none relative size-4 shrink-0 text-muted transition-transform duration-150 motion-reduce:transition-none"
          :class="open && 'rotate-90'"
        />
        <div class="pointer-events-none relative min-w-0 flex-1 space-y-1">
          <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
            <h3 class="font-medium text-highlighted">{{ say(tweak.name) }}</h3>
            <GainMark :gain="shown.gain" :percent="shown.percent" />
            <UBadge v-if="paused" color="warning" variant="subtle" size="sm" :label="t('switches.pausedBadge')" />
          </div>
          <p class="text-sm wrap-anywhere text-muted">{{ say(tweak.short) }}</p>
          <p v-if="status" class="flex items-center gap-1.5 text-xs text-toned">
            <UIcon :name="entry.state && entry.state !== 'on' ? 'nucleo:circle-warning' : 'nucleo:circle-info'" class="size-3.5 shrink-0" />{{ status }}
          </p>
          <p v-else-if="entry.now" class="text-xs text-toned">{{ t('switches.nowLine', { level: level(entry.now) }) }}</p>
        </div>
      </div>
      <!-- Beside the part that opens the row, not on top of it: a click that misses the switch does nothing -->
      <div class="flex shrink-0 items-center gap-3 px-5">
        <UInputNumber
          v-if="range"
          v-model="wanted"
          :min="range.min"
          :max="range.max"
          :disabled="blocked"
          :aria-label="t('switches.valueOf', { name: say(tweak.name) })"
          class="w-28"
          @change="numberDone"
          @keydown.enter="numberDone"
        />
        <USwitch
          v-if="single"
          :model-value="isOn"
          :disabled="blocked"
          :loading="busy !== null"
          :aria-label="say(tweak.name)"
          :data-testid="`switch-${tweak.id}`"
          @update:model-value="turn"
        />
        <USelect
          v-else
          v-model="picked"
          :items="items"
          :disabled="blocked"
          :loading="busy !== null"
          :aria-label="say(tweak.name)"
          class="w-40"
          :data-testid="`switch-${tweak.id}`"
        />
      </div>
    </div>
    <div v-if="open" :id="panel" class="border-t border-default px-5 py-4 pl-13"><TweakDetails :tweak="tweak" :entry="entry" /></div>
  </div>
</template>
