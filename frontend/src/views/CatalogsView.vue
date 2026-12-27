<script setup>
import { computed, onMounted, ref } from 'vue'

import CatalogImport from '../components/CatalogImport.vue'
import ConfirmDialog from '../components/ConfirmDialog.vue'
import ModalDialog from '../components/ModalDialog.vue'
import { countOf } from '../format'
import { useCatalogsStore } from '../stores/catalogs'
import { useOwnCompetenciesStore } from '../stores/ownCompetencies'

const store = useCatalogsStore()
const own = useOwnCompetenciesStore()

const loadError = ref(null)
const busy = ref(false)
const error = ref(null)
// The open window, or null: { type: 'import' | 'delete', catalog? }.
const dialog = ref(null)

onMounted(async () => {
  const [catalogs, ownResult] = await Promise.all([store.load(), own.load()])
  loadError.value = catalogs.message ?? ownResult.message
})

function showDelete(catalog) {
  error.value = null
  dialog.value = { type: 'delete', catalog }
}

function setOpen(open) {
  if (!open) {
    dialog.value = null
  }
}

// Phrases go with the catalog, so their number is named.
const deleteMessage = computed(() => {
  const { title, phrase_count: phrases } = dialog.value?.catalog ?? {}
  return phrases
    ? `„${title}“ wird mit allen Kompetenzen und ${countOf(phrases, 'Zeugnissatz', 'Zeugnissätzen')} gelöscht.`
    : `„${title}“ wird mit allen Kompetenzen gelöscht.`
})

async function remove() {
  busy.value = true
  error.value = null
  const result = await store.remove(dialog.value.catalog.id)
  busy.value = false
  if (result.ok) {
    dialog.value = null
  } else {
    error.value = result.message
  }
}
</script>

<template>
  <main class="mx-auto max-w-6xl p-4">
    <div class="flex items-center justify-between gap-3">
      <h1 class="text-2xl font-semibold">Kataloge</h1>
      <button
        type="button"
        class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800"
        @click="dialog = { type: 'import' }"
      >
        Katalog importieren
      </button>
    </div>
    <p class="mt-1 text-slate-600">Lehrpläne mit ihren Kompetenzen und deine eigenen Kompetenzen.</p>

    <p v-if="loadError" class="mt-4 text-red-700" role="alert">{{ loadError }}</p>
    <p v-else-if="store.list === null || own.sections === null" class="mt-4 text-slate-500">Wird geladen …</p>
    <ul v-else class="mt-4 grid gap-3">
      <li v-if="store.list.length === 0" class="text-slate-600">Es gibt noch keinen Katalog.</li>
      <li
        v-for="catalog in store.list"
        :key="catalog.id"
        class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm"
      >
        <div class="flex flex-wrap items-start justify-between gap-x-4 gap-y-2">
          <div class="min-w-0 basis-96 grow">
            <RouterLink
              :to="{ name: 'catalog', params: { catalogId: catalog.id } }"
              class="font-semibold text-teal-800 underline"
            >
              {{ catalog.title }}
            </RouterLink>
            <p class="text-sm text-slate-600">
              {{ catalog.version }} · {{ catalog.competency_count }} Kompetenzen in
              {{ catalog.section_count }} Abschnitten
            </p>
          </div>
          <button
            type="button"
            class="rounded-lg px-2 py-1 text-sm font-medium text-red-700 hover:bg-red-50"
            :aria-label="`${catalog.title} löschen`"
            @click="showDelete(catalog)"
          >
            Löschen
          </button>
        </div>
      </li>
      <li class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
        <RouterLink
          :to="{ name: 'ownCompetencies' }"
          class="font-semibold text-teal-800 underline"
        >
          Eigene Kompetenzen
        </RouterLink>
        <p class="text-sm text-slate-600">
          selbst angelegt · {{ countOf(own.count, 'Kompetenz', 'Kompetenzen') }}
        </p>
      </li>
    </ul>

    <ModalDialog
      :open="dialog?.type === 'import'"
      title="Katalog importieren"
      wide
      keep-open
      @update:open="setOpen"
    >
      <CatalogImport @imported="setOpen(false)" @cancel="setOpen(false)" />
    </ModalDialog>

    <ConfirmDialog
      :open="dialog?.type === 'delete'"
      title="Katalog löschen?"
      :message="deleteMessage"
      :busy="busy"
      :error="error"
      @confirm="remove"
      @update:open="setOpen"
    />
  </main>
</template>
