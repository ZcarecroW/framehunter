<script setup lang="ts">
import type { ButtonProps } from '@nuxt/ui'
import { computed, onMounted, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Check } from '@/bindings/Check'
import type { FindingLevel } from '@/bindings/FindingLevel'
import type { PcCheck } from '@/bindings/PcCheck'
import type { WindowsPage } from '@/bindings/WindowsPage'
import { useWords } from '@/composables/useWords'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'

const { t } = useI18n()
const { number, date } = useWords()
const { busy, run } = useWork()
const result = shallowRef<PcCheck | null>(null)
const load = async () => (result.value = (await run('load', api.pcCheck)) ?? result.value)
onMounted(load)

/** Where the user can change it: a page of Windows, or steps on the page "outside of the game". */
const PLACES: Partial<Record<Check['kind'], WindowsPage>> = {
  screenRate: 'refreshRate',
  scheduling: 'graphics',
  power: 'power',
  drive: 'storage',
  reserve: 'pageFile',
}
const GUIDED: Check['kind'][] = ['memorySpeed', 'intelBios', 'scheduling']

const tones: Record<FindingLevel, { icon: string; tone: string }> = {
  problem: { icon: 'nucleo:triangle-warning', tone: 'text-warning' },
  hint: { icon: 'nucleo:lightbulb', tone: 'text-info' },
  good: { icon: 'nucleo:circle-check', tone: 'text-success' },
}
const bad = computed(() => result.value?.findings.filter((one) => one.level !== 'good') ?? [])
const good = computed(() => result.value?.findings.filter((one) => one.level === 'good') ?? [])

/** One short line with the numbers of a check. */
function value(check: Check): string {
  switch (check.kind) {
    case 'screenRate':
      return t('check.screenRate.value', { now: check.now, best: check.best })
    case 'driver':
      return check.version
    case 'chipMemory':
    case 'memorySize':
      return t('check.gb', { n: check.gb })
    case 'cores':
      return t('check.cores.value', { n: check.cores, name: check.name })
    case 'memoryFree':
      return t('check.memoryFree.value', { n: check.freeGb })
    case 'memorySpeed':
      return t('check.memorySpeed.value', { now: check.now, rated: check.rated })
    case 'memorySticks':
      return number(check.sticks)
    case 'reserve':
      return t('check.reserve.value', { n: check.gb, file: check.pageFileGb })
    case 'drive':
      return t(check.ssd === false ? 'check.drive.valueSlow' : 'check.drive.value', { name: check.name, n: check.freeGb })
    case 'scheduling':
      return t(check.on ? 'check.on' : 'check.off')
    case 'power':
      return t(check.battery ? 'check.power.battery' : 'check.power.mains')
    case 'intelBios':
      return [check.board, check.date].filter(Boolean).join(' · ')
  }
}
function details(check: Check): Record<string, unknown> {
  return check.kind === 'driver' ? { needed: check.needed, months: check.months ?? 0 } : { ...check }
}
function actions(check: Check): ButtonProps[] {
  const list: ButtonProps[] = []
  const place = PLACES[check.kind]
  if (place) list.push({ label: t('check.open'), trailingIcon: 'nucleo:arrow-up-right', onClick: () => void run('open', () => api.openWindowsPage(place)) })
  if (check.kind === 'drive') list.unshift({ label: t('check.makeRoom'), to: '/care?view=clean' })
  if (GUIDED.includes(check.kind)) list.push({ label: t('check.guide'), to: '/switches?view=outside' })
  return list
}
const pc = computed(() => result.value?.pc)
</script>

<template>
  <div class="space-y-8" data-testid="pc-check">
    <div class="flex flex-wrap items-center gap-4">
      <p class="min-w-0 flex-1 basis-72 text-muted">{{ t('care.pcIntro') }}</p>
      <UButton color="neutral" variant="outline" icon="nucleo:refresh" :loading="busy === 'load'" @click="load">{{ t('care.checkAgain') }}</UButton>
    </div>

    <section v-if="bad.length" class="space-y-3">
      <h2 class="heading">{{ t('care.toDo') }}</h2>
      <ul class="surface divide-y divide-default">
        <li v-for="one in bad" :key="one.check.kind" class="flex gap-4 px-5 py-4" :data-testid="`finding-${one.check.kind}`">
          <UIcon :name="tones[one.level].icon" class="mt-0.5 size-5 shrink-0" :class="tones[one.level].tone" />
          <div class="min-w-0 flex-1 space-y-1">
            <p class="flex flex-wrap items-baseline gap-x-3">
              <span class="font-medium text-highlighted">{{ t(`check.${one.check.kind}.name`) }}</span>
              <span class="text-sm wrap-anywhere text-toned">{{ value(one.check) }}</span>
            </p>
            <p class="max-w-prose text-sm text-muted">{{ t(`check.${one.check.kind}.${one.level}`, details(one.check)) }}</p>
            <ul v-if="one.check.kind === 'memoryFree' && one.check.programs.length" class="flex flex-wrap gap-x-4 text-sm text-toned">
              <li v-for="program in one.check.programs" :key="program.name">{{ program.name }} <span class="text-muted">{{ t('check.gb', { n: number(program.memoryMb / 1024, 1) }) }}</span></li>
            </ul>
            <div v-if="actions(one.check).length" class="flex flex-wrap gap-2 pt-1">
              <UButton v-for="action in actions(one.check)" :key="String(action.label)" size="sm" color="neutral" variant="outline" v-bind="action" />
            </div>
          </div>
        </li>
      </ul>
    </section>

    <section v-if="good.length" class="space-y-3">
      <h2 class="heading">{{ t('care.fine') }}</h2>
      <ul class="surface grid gap-x-8 px-5 py-3 text-sm sm:grid-cols-2">
        <li v-for="one in good" :key="one.check.kind" class="flex items-start gap-2 py-1.5">
          <UIcon :name="tones.good.icon" class="mt-0.5 size-4 shrink-0" :class="tones.good.tone" />
          <span class="min-w-0"><span class="text-highlighted">{{ t(`check.${one.check.kind}.name`) }}</span> <span class="wrap-anywhere text-muted">{{ value(one.check) }}</span></span>
        </li>
      </ul>
    </section>

    <section v-if="pc" class="space-y-3">
      <h2 class="heading">{{ t('care.yourPc') }}</h2>
      <dl class="surface selectable grid grid-cols-[auto_1fr] gap-x-6 gap-y-1.5 p-5 text-sm">
        <dt class="text-muted">{{ t('care.processor') }}</dt>
        <dd>{{ pc.processor.name }}</dd>
        <dt class="text-muted">{{ t('care.chip') }}</dt>
        <dd>
          <div v-for="chip in pc.chips" :key="chip.name">
            {{ chip.name }} · {{ t('check.gb', { n: number(chip.memoryMb / 1024) }) }}<template v-if="chip.driver"> · {{ t('care.driver', { version: chip.driver }) }}</template><template v-if="chip.driverDate"> ({{ date(Date.UTC(chip.driverDate[0], chip.driverDate[1] - 1, chip.driverDate[2]) / 1000, false) }})</template>
          </div>
        </dd>
        <dt class="text-muted">{{ t('care.memory') }}</dt>
        <dd>{{ t('check.gb', { n: number(pc.memory.totalMb / 1024) }) }}<template v-if="pc.firmware.memorySpeed"> · {{ t('care.memorySpeed', { n: pc.firmware.memorySpeed }) }}</template></dd>
        <template v-if="pc.screen">
          <dt class="text-muted">{{ t('care.screen') }}</dt>
          <dd>{{ pc.screen.width }} × {{ pc.screen.height }} · {{ t('care.hertz', { n: pc.screen.hertz }) }}</dd>
        </template>
        <template v-if="pc.firmware.board">
          <dt class="text-muted">{{ t('care.board') }}</dt>
          <dd>{{ pc.firmware.board }}<template v-if="pc.firmware.biosDate"> · {{ t('care.bios', { date: pc.firmware.biosDate }) }}</template></dd>
        </template>
      </dl>
      <p class="text-xs text-muted">{{ t('care.private') }}</p>
    </section>
  </div>
</template>
