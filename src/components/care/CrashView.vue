<script setup lang="ts">
import type { ButtonProps } from '@nuxt/ui'
import { onMounted, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Crash } from '@/bindings/Crash'
import type { CrashKind } from '@/bindings/CrashKind'
import { useWords } from '@/composables/useWords'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const { date, duration } = useWords()
const { run } = useWork()
const store = useHunterStore()
const crashes = shallowRef<Crash[] | null>(null)
onMounted(async () => (crashes.value = (await run('load', () => api.crashes(60))) ?? []))

const HELP: Record<CrashKind, { label: string; to: string }[]> = {
  chipMemory: [{ label: 'crashes.toSwitches', to: '/switches?view=all' }],
  mainMemory: [{ label: 'crashes.toPc', to: '/care' }],
  chipLost: [{ label: 'crashes.toPc', to: '/care' }],
  badData: [{ label: 'crashes.toPc', to: '/care' }],
  mods: [{ label: 'crashes.toMods', to: '/mods' }],
  unknown: [{ label: 'crashes.toMods', to: '/mods' }],
}
function actions(kind: CrashKind): ButtonProps[] {
  const list: ButtonProps[] = HELP[kind].map((one) => ({ label: t(one.label), to: one.to }))
  if (['badData', 'unknown'].includes(kind) && store.game?.store === 'steam')
    list.push({ label: t('space.backButton'), disabled: store.locked, onClick: () => void run('check', api.checkGameFiles) })
  return list
}
</script>

<template>
  <div class="space-y-6" data-testid="crashes">
    <p class="max-w-prose text-muted">{{ t('crashes.intro') }}</p>
    <ul v-if="crashes?.length" class="space-y-3">
      <li v-for="(crash, i) in crashes" :key="i" class="surface flex gap-4 p-5">
        <UIcon name="nucleo:skull" class="mt-0.5 size-5 shrink-0 text-muted" />
        <div class="min-w-0 flex-1 space-y-2">
          <div>
            <h2 class="font-medium text-highlighted">{{ t(`crashes.kind.${crash.kind}.title`) }}</h2>
            <p class="text-xs text-muted">{{ date(crash.time) }}<template v-if="crash.after"> · {{ t('crashes.after', { time: duration(crash.after) }) }}</template></p>
          </div>
          <p class="max-w-prose text-sm text-default">{{ t(`crashes.kind.${crash.kind}.text`) }}</p>
          <p v-if="crash.message" class="selectable rounded-md bg-muted px-3 py-2 font-mono text-xs wrap-anywhere text-toned">{{ crash.message }}</p>
          <div class="flex flex-wrap gap-2"><UButton v-for="action in actions(crash.kind)" :key="String(action.label)" size="sm" color="neutral" variant="outline" v-bind="action" /></div>
        </div>
      </li>
    </ul>
    <UEmpty v-else-if="crashes" icon="nucleo:skull" :title="t('crashes.emptyTitle')" :description="t('crashes.emptyText')" />
  </div>
</template>
