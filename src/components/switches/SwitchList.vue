<script setup lang="ts">
// Every optimization with its own switch, sorted by what it is about.
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Area } from '@/bindings/Area'
import type { Entry } from '@/bindings/Entry'
import type { Tweak } from '@/bindings/Tweak'
import TweakRow from '@/components/switches/TweakRow.vue'
import { useWords } from '@/composables/useWords'
import { useHunterStore } from '@/stores/hunter'

const props = defineProps<{ outside: boolean }>()
const { t } = useI18n()
const { say } = useWords()
const store = useHunterStore()

const areas: Area[] = ['smoothness', 'resolution', 'light', 'world', 'effects', 'memory', 'driver', 'windows']
const search = ref('')
const onlyOn = ref(false)

const matches = (tweak: Tweak) => {
  const words = search.value.trim().toLowerCase()
  const texts = [say(tweak.name), say(tweak.short), tweak.menuName ? say(tweak.menuName) : '', ...tweak.variants.flatMap((v) => v.steps.map((s) => s.engine ?? s.menu ?? ''))]
  return !words || texts.some((text) => text.toLowerCase().includes(words))
}
const groups = computed(() =>
  areas
    .map((area) => ({
      area,
      rows: (store.catalogue?.tweaks ?? []).flatMap((tweak) => {
        const entry = store.entry(tweak.id)
        const fits = tweak.area === area && tweak.outside === props.outside && matches(tweak)
        return entry && fits && (!onlyOn.value || entry.state !== null) ? [{ tweak, entry } satisfies { tweak: Tweak; entry: Entry }] : []
      }),
    }))
    .filter((group) => group.rows.length),
)
</script>

<template>
  <div class="space-y-8">
    <div v-if="!outside" class="flex flex-wrap items-center gap-4">
      <UInput v-model="search" icon="nucleo:magnifier" :placeholder="t('switches.search')" class="min-w-56 flex-1" data-testid="switch-search" />
      <USwitch v-model="onlyOn" :label="t('switches.onlyOn', { n: store.onCount })" />
    </div>

    <div v-if="!store.entries" class="space-y-2" role="status" :aria-label="t('autopilot.loading')">
      <USkeleton v-for="n in 6" :key="n" class="h-16 w-full" />
    </div>

    <section v-for="group in groups" :key="group.area" class="space-y-3">
      <h2 class="heading">{{ t(`area.${group.area}`) }}</h2>
      <div class="surface divide-y divide-default overflow-hidden">
        <TweakRow v-for="row in group.rows" :key="row.tweak.id" :tweak="row.tweak" :entry="row.entry" />
      </div>
    </section>

    <UEmpty v-if="store.entries && !groups.length" icon="nucleo:magnifier" :title="t('switches.nothingFound')" :description="t('switches.nothingFoundText')" />
  </div>
</template>
