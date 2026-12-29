<script setup lang="ts">
// What deserves a look today. Nothing here is urgent by itself, so nothing blinks.
import type { ButtonProps } from '@nuxt/ui'
import { computed, onMounted, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { ModsView } from '@/bindings/ModsView'
import type { PcCheck } from '@/bindings/PcCheck'
import { useErrorText, useErrorToast } from '@/composables/useErrorToast'
import { useWords } from '@/composables/useWords'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const { say } = useWords()
const store = useHunterStore()
const explain = useErrorText()
const showError = useErrorToast()
const pc = shallowRef<PcCheck | null>(null)
const mods = shallowRef<ModsView | null>(null)

onMounted(async () => {
  ;[pc.value, mods.value] = await Promise.all([api.pcCheck().catch(() => null), api.mods().catch(() => null)])
})

interface Notice {
  id: string
  icon: string
  tone: 'bad' | 'warn' | 'info'
  title: string
  text?: string
  actions: ButtonProps[]
}

async function seen() {
  await api.acceptBuild().catch(showError)
  await store.refreshGame().catch(showError)
}
async function modsBack() {
  await api.parkMods(false).catch(showError)
  mods.value = await api.mods().catch(() => null)
}

const notices = computed(() => {
  const list: Notice[] = []
  const add = (notice: Notice | false | null | undefined) => {
    if (notice) list.push(notice)
  }
  const { play, game, update } = store
  if (play?.error) {
    const { title, help } = explain(play.error)
    add({ id: 'play-error', icon: 'nucleo:circle-warning', tone: 'warn', title, text: help, actions: [] })
  }
  const crash = play?.report?.crash
  add(crash && { id: 'crash', icon: 'nucleo:skull', tone: 'bad', title: t('notices.crash'), text: t(`crashes.kind.${crash.kind}.title`), actions: [{ label: t('notices.crashAction'), to: '/care?view=crashes' }] })
  add(
    play?.recording != null && {
      id: 'recording',
      icon: 'nucleo:chart-activity-2',
      tone: 'info',
      title: t('notices.recording'),
      actions: [{ label: t('notices.recordingAction'), to: `/stutters/${play.recording}` }],
    },
  )
  const modCount = mods.value?.mods.filter((one) => one.one.on).length ?? 0
  add(
    game?.updatedFrom != null && {
      id: 'updated',
      icon: 'nucleo:refresh',
      tone: 'warn',
      title: t('notices.updated'),
      text: modCount ? t('notices.updatedMods', { n: modCount }, modCount) : t('notices.updatedText'),
      actions: [
        ...(modCount ? [{ label: t('notices.updatedAction'), to: '/mods' }] : []),
        { label: t('notices.seen'), color: 'neutral', variant: 'ghost', onClick: () => void seen() } satisfies ButtonProps,
      ],
    },
  )
  add(update?.version != null && { id: 'update', icon: 'nucleo:download', tone: 'info', title: t('notices.update', { version: update.version }), actions: [{ label: t('notices.updateAction'), to: '/settings' }] })
  add(mods.value?.parked && !play?.phase && { id: 'parked', icon: 'nucleo:puzzle-piece', tone: 'warn', title: t('notices.parked'), actions: [{ label: t('notices.parkedAction'), onClick: () => void modsBack() }] })
  const lost = (store.entries ?? []).filter((entry) => entry.state === 'lost' || entry.state === 'partly')
  const names = lost.flatMap((entry) => store.tweak(entry.tweak) ?? []).map((tweak) => say(tweak.name)).join(', ')
  add(lost.length > 0 && { id: 'lost', icon: 'nucleo:circle-warning', tone: 'warn', title: t('notices.lost', { n: lost.length }, lost.length), text: names, actions: [{ label: t('notices.lostAction'), to: '/switches?view=all' }] })
  const conflicts = mods.value?.conflicts.filter((one) => one.files > 0).length ?? 0
  add(conflicts > 0 && { id: 'conflicts', icon: 'nucleo:puzzle-piece', tone: 'warn', title: t('notices.conflicts', { n: conflicts }, conflicts), actions: [{ label: t('notices.conflictsAction'), to: '/mods' }] })
  const problems = pc.value?.findings.filter((one) => one.level === 'problem') ?? []
  add(
    problems.length > 0 && {
      id: 'pc',
      icon: 'nucleo:first-aid-kit',
      tone: 'warn',
      title: t('notices.pc', { n: problems.length }, problems.length),
      text: problems.map((one) => t(`check.${one.check.kind}.name`)).join(', '),
      actions: [{ label: t('notices.pcAction'), to: '/care' }],
    },
  )
  return list
})
const tones = { bad: 'text-error', warn: 'text-warning', info: 'text-info' }
</script>

<template>
  <section class="space-y-3">
    <h2 class="heading">{{ t('notices.title') }}</h2>
    <ul v-if="notices.length" class="surface divide-y divide-default" data-testid="notices">
      <li v-for="notice in notices" :key="notice.id" class="flex flex-wrap items-center gap-x-4 gap-y-2 px-5 py-3">
        <UIcon :name="notice.icon" class="size-5 shrink-0" :class="tones[notice.tone]" />
        <div class="min-w-0 flex-1 basis-56">
          <p class="font-medium text-highlighted">{{ notice.title }}</p>
          <p v-if="notice.text" class="text-sm wrap-anywhere text-muted">{{ notice.text }}</p>
        </div>
        <div class="flex gap-2">
          <UButton v-for="action in notice.actions" :key="String(action.label)" color="neutral" variant="outline" size="sm" v-bind="action" />
        </div>
      </li>
    </ul>
    <p v-else-if="pc && mods" class="flex items-center gap-2 text-sm text-muted"><UIcon name="nucleo:circle-check" class="size-4 text-success" />{{ t('notices.none') }}</p>
  </section>
</template>
