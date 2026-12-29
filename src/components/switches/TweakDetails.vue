<script setup lang="ts">
// Everything about an optimization that does not fit into one sentence.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Entry } from '@/bindings/Entry'
import type { Tweak } from '@/bindings/Tweak'
import type { Variant } from '@/bindings/Variant'
import EvidenceMark from '@/components/EvidenceMark.vue'
import ExternalLink from '@/components/ExternalLink.vue'
import GainMark from '@/components/GainMark.vue'
import { useWords } from '@/composables/useWords'
import { stepText } from '@/lib/steps'
import { useHunterStore } from '@/stores/hunter'

const props = defineProps<{ tweak: Tweak; entry?: Entry }>()
const { t } = useI18n()
const { say, variantName, level } = useWords()
const store = useHunterStore()

const variants = computed(() => [...props.tweak.variants].sort((a, b) => a.visible - b.visible || a.gain - b.gain))
const sources = computed(() => props.tweak.sources.map((id) => store.catalogue?.sources[id]).filter((source) => source !== undefined))
const paused = computed(() => {
  const hurdle = props.entry?.hurdle
  return hurdle && typeof hurdle === 'object' ? hurdle.paused : null
})
const lines = (variant: Variant) => variant.steps.map((step) => stepText(step, t))
</script>

<template>
  <div class="space-y-4 text-sm">
    <UAlert
      v-if="paused"
      color="warning"
      variant="subtle"
      icon="nucleo:triangle-warning"
      :title="t('switches.pausedTitle')"
      :description="t(`switches.paused.${paused.kind}`, { name: paused.name })"
    />
    <p class="max-w-prose text-default">{{ say(tweak.notice) }}</p>
    <p v-if="tweak.caution" class="flex max-w-prose gap-2 text-default">
      <UIcon name="nucleo:circle-warning" class="mt-0.5 size-4 shrink-0 text-warning" />{{ say(tweak.caution) }}
    </p>

    <table class="w-full text-left">
      <thead class="sr-only">
        <tr>
          <th>{{ t('switches.step') }}</th>
          <th>{{ t('gain.label') }}</th>
          <th>{{ t('visible.label') }}</th>
          <th>{{ t('switches.lines') }}</th>
        </tr>
      </thead>
      <tbody class="divide-y divide-default border-y border-default">
        <tr v-for="variant in variants" :key="variant.id" class="align-top">
          <td class="py-2 pr-4 font-medium text-highlighted">{{ variantName(variant) }}</td>
          <td class="py-2 pr-4"><GainMark :gain="variant.gain" :percent="variant.percent" /></td>
          <td class="py-2 pr-4 text-xs whitespace-nowrap text-toned">{{ t(`visible.${variant.visible}`) }}</td>
          <td class="selectable py-2 font-mono text-xs wrap-anywhere text-muted">
            <div v-for="line in lines(variant)" :key="line">{{ line }}</div>
          </td>
        </tr>
      </tbody>
    </table>

    <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5 text-toned">
      <template v-if="entry?.now">
        <dt class="text-muted">{{ t('switches.now') }}</dt>
        <dd>{{ level(entry.now) }}</dd>
      </template>
      <template v-if="tweak.menuName">
        <dt class="text-muted">{{ t('switches.menuName') }}</dt>
        <dd>{{ say(tweak.menuName) }}</dd>
      </template>
      <dt class="text-muted">{{ t('evidence.label') }}</dt>
      <dd class="space-y-0.5">
        <EvidenceMark :evidence="tweak.evidence" />
        <p class="max-w-prose">{{ t(`evidence.${tweak.evidence}.text`) }}</p>
      </dd>
      <template v-if="sources.length">
        <dt class="text-muted">{{ t('switches.sources') }}</dt>
        <dd class="flex flex-col items-start gap-0.5">
          <ExternalLink v-for="source in sources" :key="source.url" :url="source.url">{{ source.title }}</ExternalLink>
        </dd>
      </template>
    </dl>
  </div>
</template>
