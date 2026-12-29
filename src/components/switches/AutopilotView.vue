<script setup lang="ts">
import { computed, ref, shallowRef, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Advice } from '@/bindings/Advice'
import type { Goal } from '@/bindings/Goal'
import type { Hurdle } from '@/bindings/Hurdle'
import type { Proposal } from '@/bindings/Proposal'
import EvidenceMark from '@/components/EvidenceMark.vue'
import GainMark from '@/components/GainMark.vue'
import PlanDialog from '@/components/switches/PlanDialog.vue'
import TweakDetails from '@/components/switches/TweakDetails.vue'
import { useErrorToast } from '@/composables/useErrorToast'
import { useLoad } from '@/composables/useLoad'
import { useWords } from '@/composables/useWords'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'
import { useHunterStore } from '@/stores/hunter'

const { t } = useI18n()
const { say, choiceName, level } = useWords()
const store = useHunterStore()
const { busy, run } = useWork()
const showError = useErrorToast()
const plan = useOverlay().create(PlanDialog)

const goals: { value: Goal; icon: string }[] = [
  { value: 'smooth', icon: 'nucleo:water-wave' },
  { value: 'fps', icon: 'nucleo:bolt-speed' },
  { value: 'looks', icon: 'nucleo:eye' },
  { value: 'weak', icon: 'nucleo:game-console-handheld' },
]
const goal = ref<Goal>(store.settings?.goal ?? 'smooth')
const advice = shallowRef<Advice | null>(null)
const chosen = ref(new Set<string>())
const opened = ref<string | null>(null)
/** Number of changes that were just made. */
const done = ref(0)

const { loading, load } = useLoad(
  () => api.advise(goal.value),
  (next) => {
    advice.value = next
    chosen.value = new Set(next.proposals.filter((one) => one.solid).map((one) => one.choice.tweak))
  },
)
watch(goal, (value) => {
  done.value = 0
  void load()
  store.saveSettings({ goal: value }).catch(showError)
})
// A change on the other tab, or the game was closed
watch(() => store.entries, load, { immediate: true })

const groups = computed(() => {
  const all = (advice.value?.proposals ?? []).flatMap((proposal) => {
    const tweak = store.tweak(proposal.choice.tweak)
    return tweak ? [{ proposal, tweak }] : []
  })
  const strength = (one: (typeof all)[number]) => one.tweak.variants.find((v) => v.id === one.proposal.choice.variant)?.gain ?? 0
  all.sort((a, b) => strength(b) - strength(a))
  return [
    { id: 'solid', title: t('autopilot.solid'), text: t('autopilot.solidText'), rows: all.filter((one) => one.proposal.solid) },
    { id: 'try', title: t('autopilot.try'), text: t('autopilot.tryText'), rows: all.filter((one) => !one.proposal.solid) },
  ].filter((group) => group.rows.length)
})
const hurdles = computed(() => Object.entries(advice.value?.hurdles ?? {}).filter((one): one is [string, Hurdle] => one[1] !== undefined))
const needsStart = computed(() => hurdles.value.some(([, hurdle]) => hurdle === 'startGameFirst'))
const paused = computed(() => hurdles.value.filter(([, hurdle]) => typeof hurdle === 'object').map(([id]) => id))
const names = (ids: string[]) => ids.map((id) => store.tweak(id)).flatMap((tweak) => (tweak ? [say(tweak.name)] : [])).join(', ')

function variantOf(proposal: Proposal) {
  return store.tweak(proposal.choice.tweak)?.variants.find((one) => one.id === proposal.choice.variant)
}

function toggle(id: string, on: boolean | 'indeterminate') {
  const next = new Set(chosen.value)
  if (on === true) next.add(id)
  else next.delete(id)
  chosen.value = next
}

async function apply() {
  const choices = (advice.value?.proposals ?? []).map((one) => one.choice).filter((one) => chosen.value.has(one.tweak))
  const outcome = await run('preview', () => api.preview(choices, []))
  if (!outcome) return
  const label = t('autopilot.apply', { n: choices.length }, choices.length)
  if (!(await plan.open({ outcome, confirmLabel: label }).result)) return
  if (await run('apply', () => store.change(choices, []))) done.value = choices.length
}
</script>

<template>
  <div class="space-y-8" data-testid="autopilot">
    <section class="space-y-3">
      <h2 id="goal-label" class="heading">{{ t('autopilot.goalTitle') }}</h2>
      <div role="radiogroup" aria-labelledby="goal-label" class="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
        <label
          v-for="one in goals"
          :key="one.value"
          class="surface relative flex cursor-pointer gap-3 p-4 has-focus-visible:outline-2 has-focus-visible:outline-primary"
          :class="goal === one.value ? 'ring-2 ring-primary' : 'hover:bg-elevated'"
        >
          <input v-model="goal" type="radio" name="goal" :value="one.value" class="sr-only" :data-testid="`goal-${one.value}`" />
          <UIcon :name="one.icon" class="mt-0.5 size-5 shrink-0" :class="goal === one.value ? 'text-primary' : 'text-muted'" />
          <span class="space-y-0.5">
            <span class="block font-medium text-highlighted">{{ t(`goals.${one.value}.name`) }}</span>
            <span class="block text-sm text-muted">{{ t(`goals.${one.value}.text`) }}</span>
          </span>
        </label>
      </div>
    </section>

    <UAlert
      v-if="done"
      color="success"
      variant="subtle"
      icon="nucleo:circle-check"
      :title="t('autopilot.doneTitle', { n: done }, done)"
      :description="t('autopilot.doneText')"
      :actions="[{ label: t('autopilot.measure'), color: 'neutral', variant: 'outline', to: '/stutters' }]"
      data-testid="autopilot-done"
    />
    <UAlert v-if="needsStart" color="info" variant="subtle" icon="nucleo:circle-info" :description="t('autopilot.needsStart')" />

    <div v-if="loading && !advice" class="space-y-2" role="status" :aria-label="t('autopilot.loading')">
      <USkeleton v-for="n in 5" :key="n" class="h-16 w-full" />
    </div>

    <section v-for="group in groups" :key="group.id" class="space-y-3">
      <div class="space-y-0.5">
        <h2 class="heading">{{ group.title }}</h2>
        <p class="max-w-prose text-sm text-muted">{{ group.text }}</p>
      </div>
      <ul class="surface divide-y divide-default overflow-hidden">
        <li v-for="{ proposal, tweak } in group.rows" :key="tweak.id" :data-testid="`proposal-${tweak.id}`">
          <div class="flex items-center gap-4 px-5 py-3">
            <UCheckbox
              :model-value="chosen.has(tweak.id)"
              :aria-label="say(tweak.name)"
              @update:model-value="toggle(tweak.id, $event)"
            />
            <div class="min-w-0 flex-1 space-y-0.5">
              <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
                <span class="font-medium text-highlighted">{{ say(tweak.name) }}</span>
                <span class="flex items-center gap-1.5 text-sm text-toned">
                  <template v-if="proposal.now">
                    {{ level(proposal.now) }}<UIcon name="nucleo:arrow-right" class="size-3.5 text-muted" />
                  </template>
                  {{ choiceName(tweak, proposal.choice) }}
                </span>
              </div>
              <div class="flex flex-wrap items-center gap-x-4 gap-y-1">
                <GainMark :gain="variantOf(proposal)?.gain ?? 0" :percent="variantOf(proposal)?.percent" />
                <span class="text-xs text-toned">{{ t(`visible.${variantOf(proposal)?.visible ?? 0}`) }}</span>
                <EvidenceMark :evidence="tweak.evidence" />
              </div>
            </div>
            <UButton
              color="neutral"
              variant="ghost"
              :trailing-icon="opened === tweak.id ? 'nucleo:chevron-up' : 'nucleo:chevron-down'"
              :aria-expanded="opened === tweak.id"
              :aria-label="t('autopilot.whyOf', { name: say(tweak.name) })"
              @click="opened = opened === tweak.id ? null : tweak.id"
            >
              {{ t('autopilot.why') }}
            </UButton>
          </div>
          <div v-if="opened === tweak.id" class="border-t border-default px-5 py-4 pl-13"><TweakDetails :tweak="tweak" /></div>
        </li>
      </ul>
    </section>

    <UEmpty
      v-if="advice && !groups.length && !needsStart"
      icon="nucleo:circle-check"
      :title="t('autopilot.emptyTitle')"
      :description="t('autopilot.emptyText')"
    />

    <div v-if="advice && (advice.already.length || paused.length)" class="space-y-1 text-sm text-muted">
      <p v-if="advice.already.length">{{ t('autopilot.already', { names: names(advice.already) }) }}</p>
      <p v-if="paused.length">{{ t('autopilot.paused', { names: names(paused) }) }}</p>
    </div>

    <div v-if="groups.length" class="sticky -bottom-3 z-10 -mx-2 px-2">
      <div class="level-overlay flex flex-wrap items-center gap-3 rounded-lg px-5 py-3 shadow-lg ring ring-default">
        <p class="min-w-0 flex-1 text-sm text-toned" aria-live="polite">{{ t('autopilot.chosen', { n: chosen.size }, chosen.size) }}</p>
        <UButton
          icon="nucleo:check"
          :disabled="!chosen.size || store.locked || loading"
          :loading="busy === 'preview' || busy === 'apply'"
          data-testid="autopilot-apply"
          @click="apply"
        >
          {{ t('autopilot.review') }}
        </UButton>
      </div>
    </div>
  </div>
</template>
