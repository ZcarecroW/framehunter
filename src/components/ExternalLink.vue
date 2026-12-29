<script setup lang="ts">
// Opens in the user's browser, never inside of the app.
import { openUrl } from '@tauri-apps/plugin-opener'
import { useErrorToast } from '@/composables/useErrorToast'

const props = defineProps<{ url: string }>()
const showError = useErrorToast()
</script>

<template>
  <a
    :href="props.url"
    class="inline-flex items-baseline gap-1 text-primary underline decoration-primary/40 underline-offset-2 hover:decoration-primary focus-visible:outline-2 focus-visible:outline-primary"
    :title="props.url"
    @click.prevent="openUrl(props.url).catch(showError)"
  >
    <slot>{{ props.url }}</slot>
    <UIcon name="nucleo:arrow-up-right" class="size-3 self-center" />
  </a>
</template>
