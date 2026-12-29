<script setup lang="ts">
import { onMounted, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Myth } from '@/bindings/Myth'
import type { Verdict } from '@/bindings/Verdict'
import ExternalLink from '@/components/ExternalLink.vue'
import { useWords } from '@/composables/useWords'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const { say } = useWords()
const store = useHunterStore()
/** Names that do exist in the user's game after all; `null` = could not be looked up. */
const known = shallowRef<string[] | null>(null)
const looked = ref(false)
/** Lines in the user's own files that do nothing. */
const dead = ref(0)

const verdicts: Record<Verdict, { icon: string; color: 'neutral' | 'warning' | 'error' }> = {
  nothing: { icon: 'nucleo:ghost', color: 'neutral' },
  partly: { icon: 'nucleo:circle-info', color: 'warning' },
  harmful: { icon: 'nucleo:triangle-warning', color: 'error' },
}
const missing = (myth: Myth) => myth.missing.filter((name) => !known.value?.includes(name))

onMounted(async () => {
  // Without the game the page still says everything, only the look into the user's own files is left out
  known.value = store.missing ? null : await api.knownNames().catch(() => null)
  looked.value = true
  if (store.missing) return
  const found = await api.leftovers().catch(() => null)
  dead.value = found?.lines.filter((line) => ['unknown', 'overruled', 'sameAsGame'].includes(line.verdict)).length ?? 0
})
</script>

<template>
  <UDashboardPanel id="myths">
    <template #header><UDashboardNavbar :title="t('nav.myths')" /></template>
    <template #body>
      <div class="mx-auto w-full max-w-3xl space-y-6" data-testid="myths-page">
        <p class="max-w-prose text-muted">{{ t('myths.intro') }}</p>
        <UAlert
          v-if="dead"
          color="info"
          variant="subtle"
          icon="nucleo:magnifier"
          :title="t('myths.dead', { n: dead }, dead)"
          :actions="[{ label: t('myths.deadShow'), color: 'neutral', variant: 'outline', to: '/care?view=clean' }]"
          data-testid="myths-dead"
        />
        <article v-for="myth in store.catalogue?.myths" :key="myth.id" class="surface space-y-3 p-5">
          <div class="flex flex-wrap items-start justify-between gap-3">
            <h2 class="heading min-w-0 flex-1">{{ t('myths.quote', { tip: say(myth.tip) }) }}</h2>
            <UBadge :color="verdicts[myth.verdict].color" variant="subtle" :icon="verdicts[myth.verdict].icon" :label="t(`myths.verdict.${myth.verdict}`)" />
          </div>
          <p class="max-w-prose text-sm text-default">{{ say(myth.why) }}</p>
          <div v-if="known && myth.missing.length" class="space-y-1 text-sm text-toned">
            <p v-if="missing(myth).length" class="flex gap-2">
              <UIcon name="nucleo:magnifier" class="mt-0.5 size-4 shrink-0 text-muted" />
              <span>
                {{ t('myths.looked') }}
                <span class="selectable font-mono text-xs wrap-anywhere">{{ missing(myth).join(', ') }}</span>
              </span>
            </p>
            <p v-if="missing(myth).length < myth.missing.length" class="flex gap-2">
              <UIcon name="nucleo:circle-info" class="mt-0.5 size-4 shrink-0 text-info" />{{ t('myths.nowThere') }}
            </p>
          </div>
          <p v-if="myth.sources.length" class="flex flex-wrap gap-x-4 gap-y-1 text-xs">
            <ExternalLink v-for="id in myth.sources" :key="id" :url="store.catalogue!.sources[id]!.url">{{ store.catalogue!.sources[id]!.title }}</ExternalLink>
          </p>
        </article>
      </div>
    </template>
  </UDashboardPanel>
</template>
