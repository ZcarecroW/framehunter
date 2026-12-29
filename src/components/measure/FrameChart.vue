<script setup lang="ts">
// How long each picture stood on the screen. One line for the usual time, a mark for every hitch. uPlot draws on a
// canvas, so the colours are read from the theme and drawn again when it changes; everything in the chart is also in the
// list of hitches below it.
import 'uplot/dist/uPlot.min.css'

import uPlot from 'uplot'
import { computed, onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useColorMode, useResizeObserver } from '@vueuse/core'
import type { Analysis } from '@/bindings/Analysis'
import type { Cause } from '@/bindings/Cause'
import { useWords } from '@/composables/useWords'

const props = defineProps<{ analysis: Analysis; hertz: number; cause?: Cause | null }>()
const { t, locale } = useI18n()
const { number, duration } = useWords()
const host = useTemplateRef<HTMLDivElement>('host')
const mode = useColorMode()
const HEIGHT = 260
let chart: uPlot | undefined

const hover = ref<{ left: number; top: number; index: number } | null>(null)
const point = computed(() => (hover.value ? props.analysis.curve[hover.value.index] : undefined))
/** The hitch at the pointer, if there is one within a step of the curve. */
const near = computed(() => {
  const at = point.value?.at
  if (at === undefined) return undefined
  const step = (props.analysis.curve[1]?.at ?? 1) - (props.analysis.curve[0]?.at ?? 0)
  return props.analysis.hitches.filter((one) => Math.abs(one.at - at) <= Math.max(step, 0.5)).sort((a, b) => b.ms - a.ms)[0]
})

/** Long freezes would press the rest of the curve flat: they stand at the upper edge. */
const top = computed(() => {
  const usual = Math.max(...props.analysis.curve.map((one) => one.usual), 1000 / props.hertz)
  const worst = [...props.analysis.hitches].map((one) => one.ms).sort((a, b) => a - b)
  const most = worst[Math.floor(worst.length * 0.9)] ?? 0
  return Math.max(usual * 2.2, Math.min(most * 1.15, 250), 40)
})

const colour = (name: string) => getComputedStyle(host.value!).getPropertyValue(name).trim()

function draw() {
  if (!host.value) return
  chart?.destroy()
  const ink = { line: colour('--ui-text-toned'), grid: colour('--ui-border'), text: colour('--ui-text-muted'), hitch: colour('--ui-error'), bg: colour('--fabula-raised') }
  const font = `12px ${getComputedStyle(host.value).fontFamily}`
  const axis = { stroke: ink.text, font, grid: { stroke: ink.grid, width: 1 }, ticks: { show: false } } satisfies uPlot.Axis
  const dpr = window.devicePixelRatio

  const target = (u: uPlot) => {
    const y = Math.round(u.valToPos(1000 / props.hertz, 'y', true))
    const { ctx, bbox } = u
    ctx.save()
    ctx.strokeStyle = ink.text
    ctx.lineWidth = 1.5 * dpr
    ctx.setLineDash([6 * dpr, 4 * dpr])
    ctx.beginPath()
    ctx.moveTo(bbox.left, y)
    ctx.lineTo(bbox.left + bbox.width, y)
    ctx.stroke()
    ctx.restore()
  }
  const hitches = (u: uPlot) => {
    const { ctx } = u
    ctx.save()
    for (const one of props.analysis.hitches) {
      if (one.at < u.scales.x!.min! || one.at > u.scales.x!.max!) continue
      const faded = props.cause && one.cause !== props.cause
      const x = u.valToPos(one.at, 'x', true)
      const y = u.valToPos(Math.min(one.ms, top.value * 0.97), 'y', true)
      ctx.globalAlpha = faded ? 0.18 : 1
      ctx.beginPath()
      ctx.arc(x, y, 6 * dpr, 0, Math.PI * 2)
      ctx.fillStyle = ink.bg
      ctx.fill()
      ctx.beginPath()
      ctx.arc(x, y, 4 * dpr, 0, Math.PI * 2)
      ctx.fillStyle = ink.hitch
      ctx.fill()
    }
    ctx.restore()
  }

  chart = new uPlot(
    {
      width: host.value.clientWidth,
      height: HEIGHT,
      legend: { show: false },
      padding: [12, 8, 0, 0],
      cursor: { y: false, points: { show: false }, drag: { x: true, y: false } },
      scales: { x: { time: false }, y: { range: () => [0, top.value] } },
      axes: [
        // Steps people know from clocks
        { ...axis, size: 26, space: 70, incrs: [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600], values: (_u, ticks) => ticks.map((tick) => duration(tick)) },
        { ...axis, size: 56, values: (_u, ticks) => ticks.map((tick) => t('measure.ms', { n: number(tick) })) },
      ],
      series: [{}, { stroke: ink.line, width: 2, points: { show: false } }],
      hooks: {
        drawAxes: [target],
        draw: [hitches],
        setCursor: [
          (u) => {
            const { idx, left } = u.cursor
            hover.value = idx == null || left == null || left < 0 ? null : { left: left + u.over.offsetLeft, top: 8, index: idx }
          },
        ],
      },
    },
    [props.analysis.curve.map((one) => one.at), props.analysis.curve.map((one) => one.usual)],
    host.value,
  )
}

onMounted(draw)
watch([() => props.analysis, () => props.cause, mode.state, locale], () => requestAnimationFrame(draw))
useResizeObserver(host, () => chart?.setSize({ width: host.value!.clientWidth, height: HEIGHT }))
onBeforeUnmount(() => chart?.destroy())
</script>

<template>
  <figure class="space-y-2">
    <figcaption class="flex flex-wrap items-center gap-x-5 gap-y-1 text-xs text-toned">
      <span class="flex items-center gap-1.5"><span class="h-0.5 w-4 rounded-full bg-(--ui-text-toned)" aria-hidden="true" />{{ t('measure.legendUsual') }}</span>
      <span class="flex items-center gap-1.5"><span class="size-2 rounded-full bg-(--ui-error)" aria-hidden="true" />{{ t('measure.legendHitch') }}</span>
      <span class="flex items-center gap-1.5"><span class="w-4 border-t-[1.5px] border-dashed border-(--ui-text-muted)" aria-hidden="true" />{{ t('measure.legendTarget', { hz: hertz }) }}</span>
      <span class="ml-auto text-muted">{{ t('measure.zoomHint') }}</span>
    </figcaption>
    <div class="relative">
      <div ref="host" class="frame-chart" role="img" :aria-label="t('measure.chartLabel', { n: analysis.hitches.length }, analysis.hitches.length)" />
      <div
        v-if="hover && point"
        class="level-overlay pointer-events-none absolute z-10 rounded-md px-3 py-2 text-xs shadow-md ring ring-default"
        :class="hover.left > (host?.clientWidth ?? 0) / 2 ? '-translate-x-[calc(100%+12px)]' : 'translate-x-3'"
        :style="{ left: `${hover.left}px`, top: `${hover.top}px` }"
      >
        <p class="text-muted">{{ duration(point.at) }}</p>
        <p><strong class="font-semibold text-highlighted">{{ t('measure.fps', { n: number(1000 / point.usual) }) }}</strong> · {{ t('measure.ms', { n: number(point.usual, 1) }) }}</p>
        <p v-if="near" class="mt-1 flex items-center gap-1.5">
          <span class="size-2 rounded-full bg-(--ui-error)" aria-hidden="true" />
          <strong class="font-semibold text-highlighted">{{ t('measure.ms', { n: number(near.ms) }) }}</strong> {{ t(`cause.${near.cause}.name`) }}
        </p>
      </div>
    </div>
  </figure>
</template>

<style scoped>
.frame-chart :deep(.u-select) {
  background: var(--ui-bg-accented);
}
.frame-chart :deep(.u-cursor-x) {
  border-right: 1px solid var(--ui-border-accented);
}
</style>
