<script setup>
import { computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'

import CatalogTree from '../components/CatalogTree.vue'
import { useCatalogsStore } from '../stores/catalogs'

const store = useCatalogsStore()
const route = useRoute()

const catalog = computed(() => store.current)
const loadError = ref(null)

watch(
  () => route.params.catalogId,
  async (id) => {
    if (id) {
      const result = await store.loadCurrent(id)
      loadError.value = result.message
    }
  },
  { immediate: true },
)
</script>

<template>
  <main class="mx-auto max-w-6xl p-4">
    <RouterLink :to="{ name: 'catalogs' }" class="text-sm text-teal-800 underline">
      Alle Kataloge
    </RouterLink>

    <p v-if="loadError" class="mt-4 text-red-700" role="alert">{{ loadError }}</p>
    <p v-else-if="!catalog" class="mt-4 text-slate-500">Wird geladen …</p>
    <template v-else>
      <h1 class="mt-3 text-2xl font-semibold">{{ catalog.title }}</h1>
      <p class="mt-1 text-slate-600">
        {{ catalog.version }} · {{ catalog.competency_count }} Kompetenzen in
        {{ catalog.section_count }} Abschnitten
      </p>
      <p class="mt-1 text-sm break-words text-slate-500">Quelle: {{ catalog.source }}</p>
      <div class="mt-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
        <p class="mb-3 text-slate-600">Die Schülerinnen und Schüler …</p>
        <CatalogTree :sections="catalog.sections" />
      </div>
    </template>
  </main>
</template>
