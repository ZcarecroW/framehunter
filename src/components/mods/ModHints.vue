<script setup lang="ts">
// What a mod can do beyond the game, as far as its files tell. Shown the same way before and after installing.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Hint } from '@/bindings/Hint'
import type { ModAbout } from '@/bindings/ModAbout'

const props = defineProps<{ about: ModAbout }>()
const { t } = useI18n()

const icons: Record<Hint, string> = {
  compiled: 'nucleo:lock',
  hidden: 'nucleo:eye-slash',
  internet: 'nucleo:globe',
  programs: 'nucleo:window-layout',
  deletes: 'nucleo:trash',
}
const marks = computed(() => [
  ...props.about.hints.map((hint) => ({ id: hint, icon: icons[hint], loud: hint === 'hidden', label: t(`mods.hint.${hint}.name`), text: t(`mods.hint.${hint}.text`) })),
  ...(props.about.config.length ? [{ id: 'config', icon: 'nucleo:file', loud: true, label: t('mods.hint.config.name'), text: t('mods.hint.config.text', { files: props.about.config.join(', ') }) }] : []),
])
</script>

<template>
  <ul v-if="marks.length" class="flex flex-wrap gap-x-4 gap-y-1">
    <li v-for="mark in marks" :key="mark.id">
      <UTooltip :text="mark.text" :ui="{ content: 'h-auto max-w-80 py-1.5', text: 'whitespace-normal' }">
        <span class="inline-flex items-center gap-1.5 text-xs" :class="mark.loud ? 'text-warning' : 'text-toned'">
          <UIcon :name="mark.icon" class="size-3.5" />{{ mark.label }}
        </span>
      </UTooltip>
    </li>
  </ul>
</template>
