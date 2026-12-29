<script setup lang="ts">
// Steps for things FrameHunter leaves to the user on purpose.
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Guide } from '@/bindings/Guide'
import ExternalLink from '@/components/ExternalLink.vue'
import { useCopy } from '@/composables/useCopy'
import { useWords } from '@/composables/useWords'

defineProps<{ guide: Guide }>()
const { t } = useI18n()
const { say } = useWords()
const open = ref(false)
const { copied, copy } = useCopy()
</script>

<template>
  <UCollapsible v-model:open="open" :unmount-on-hide="true">
    <button
      type="button"
      class="flex w-full items-center gap-4 px-5 py-3.5 text-left hover:bg-elevated focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-primary"
    >
      <UIcon
        name="nucleo:chevron-right"
        class="size-4 shrink-0 text-muted transition-transform duration-150 motion-reduce:transition-none"
        :class="open && 'rotate-90'"
      />
      <span class="min-w-0 space-y-0.5">
        <span class="block font-medium text-highlighted">{{ say(guide.name) }}</span>
        <span class="block text-sm text-muted">{{ say(guide.short) }}</span>
      </span>
    </button>
    <template #content>
      <div class="border-t border-default px-5 py-4 pl-13 text-sm"><div class="max-w-prose space-y-3">
        <ol class="list-decimal space-y-1.5 pl-5 marker:text-muted">
          <li v-for="(step, i) in guide.steps" :key="i">{{ say(step) }}</li>
        </ol>
        <div v-if="guide.copy" class="flex items-center gap-2">
          <code class="selectable rounded-sm bg-muted px-2 py-1 font-mono text-xs">{{ guide.copy }}</code>
          <UButton size="sm" color="neutral" variant="outline" :icon="copied ? 'nucleo:clipboard-check' : 'nucleo:copy'" @click="copy(guide.copy)">
            {{ copied ? t('common.copied') : t('common.copy') }}
          </UButton>
        </div>
        <p v-if="guide.caution" class="flex gap-2">
          <UIcon name="nucleo:circle-warning" class="mt-0.5 size-4 shrink-0 text-warning" />{{ say(guide.caution) }}
        </p>
        <p v-if="guide.url"><ExternalLink :url="guide.url">{{ t('guides.more') }}</ExternalLink></p>
      </div></div>
    </template>
  </UCollapsible>
</template>
