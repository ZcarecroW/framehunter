<script setup lang="ts">
// One topic of the start page: how it stands, and the way there.
import type { ButtonProps } from '@nuxt/ui'

defineProps<{ icon: string; title: string; value?: string; text: string; action: ButtonProps }>()
</script>

<template>
  <section class="surface flex flex-col gap-4 p-5">
    <h2 class="heading flex items-center gap-2.5"><UIcon :name="icon" class="size-5 shrink-0 text-muted" />{{ title }}</h2>
    <div class="flex-1 space-y-1">
      <p v-if="value" class="text-2xl font-semibold tracking-tight text-highlighted">{{ value }}</p>
      <p class="text-sm wrap-anywhere text-muted">{{ text }}</p>
    </div>
    <UButton color="neutral" variant="outline" class="self-start" v-bind="action" />
  </section>
</template>
