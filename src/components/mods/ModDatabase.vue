<script setup lang="ts">
import { computed, onMounted, ref, shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import type { Database } from '@/bindings/Database'
import type { DatabaseEntry } from '@/bindings/DatabaseEntry'
import ExternalLink from '@/components/ExternalLink.vue'
import { useWords } from '@/composables/useWords'
import { useWork } from '@/composables/useWork'
import { api } from '@/lib/ipc'

const props = defineProps<{ installed: Set<string>; loading: string | null }>()
const emit = defineEmits<{ get: [DatabaseEntry] }>()
const { t } = useI18n()
const { ago } = useWords()
const { busy, run } = useWork()
const database = shallowRef<Database | null>(null)
const search = ref('')
const category = ref('all')

const refresh = async () => {
  const next = await run('refresh', () => api.modDatabase(true))
  if (next) database.value = next
}
onMounted(async () => {
  database.value = (await run('load', () => api.modDatabase(false))) ?? null
  const age = Date.now() / 1000 - (database.value?.loaded ?? 0)
  if (age > 6 * 3600) await refresh()
})

const entries = computed(() => database.value?.entries ?? [])
const categories = computed(() => [
  { label: t('mods.allCategories'), value: 'all' },
  ...[...new Set(entries.value.flatMap((one) => one.categories))].sort().map((value) => ({ label: value, value })),
])
const shown = computed(() => {
  const words = search.value.trim().toLowerCase()
  return entries.value.filter(
    (one) =>
      (category.value === 'all' || one.categories.includes(category.value)) &&
      (!words || [one.name, one.about.text, one.about.authors].some((text) => text?.toLowerCase().includes(words))),
  )
})
</script>

<template>
  <div class="space-y-6" data-testid="mod-database">
    <p class="max-w-prose text-sm text-muted">{{ t('mods.databaseText') }}</p>
    <div class="flex flex-wrap items-center gap-3">
      <UInput v-model="search" icon="nucleo:magnifier" :placeholder="t('mods.search')" class="min-w-56 flex-1" />
      <USelect v-model="category" :items="categories" class="w-44" :aria-label="t('mods.category')" />
      <UButton color="neutral" variant="outline" icon="nucleo:refresh" :loading="busy === 'refresh'" @click="refresh">{{ t('mods.refresh') }}</UButton>
    </div>
    <div v-if="busy && !entries.length" class="space-y-2" role="status" :aria-label="t('mods.loadingList')"><USkeleton v-for="n in 5" :key="n" class="h-20 w-full" /></div>
    <ul v-if="shown.length" class="surface divide-y divide-default">
      <li v-for="one in shown" :key="one.id" class="flex flex-wrap items-start gap-4 px-5 py-4">
        <div class="min-w-0 flex-1 basis-72 space-y-1">
          <h3 class="font-medium wrap-anywhere text-highlighted">{{ one.name }}</h3>
          <p v-if="one.about.text" class="text-sm wrap-anywhere text-muted">{{ one.about.text }}</p>
          <p class="flex flex-wrap items-center gap-x-3 text-xs text-toned">
            <span v-if="one.about.version">{{ one.about.version }}</span>
            <span v-if="one.about.authors" class="wrap-anywhere">{{ one.about.authors }}</span>
            <span v-for="tag in one.categories" :key="tag" class="text-muted">{{ tag }}</span>
            <ExternalLink :url="one.page">{{ t('mods.sourceCode') }}</ExternalLink>
          </p>
        </div>
        <span v-if="props.installed.has(one.id)" class="flex items-center gap-1.5 text-sm text-toned"><UIcon name="nucleo:check" class="size-4 text-success" />{{ t('mods.installed') }}</span>
        <UButton v-else-if="one.download" color="neutral" variant="outline" icon="nucleo:download" :loading="loading === one.id" :disabled="loading !== null" @click="emit('get', one)">{{ t('mods.get') }}</UButton>
      </li>
    </ul>
    <UEmpty v-else-if="database && !busy" icon="nucleo:magnifier" :title="t('mods.noneFound')" :description="t(entries.length ? 'mods.noneFoundText' : 'mods.listEmpty')" />
    <p v-if="database?.loaded" class="text-xs text-muted">{{ t('mods.loadedAgo', { ago: ago(database.loaded) }) }}</p>
  </div>
</template>
