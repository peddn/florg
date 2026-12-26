<script setup>
import { onMounted, ref } from 'vue'

import { useCatalogsStore } from '../stores/catalogs'
import BusyButton from './BusyButton.vue'
import CatalogTree from './CatalogTree.vue'

const emit = defineEmits(['imported', 'cancel'])

const store = useCatalogsStore()

// The content of the chosen file or curriculum.
const text = ref('')
// Whether the text comes from the file input.
const fromFile = ref(false)
// The answer of the backend to a dry run, or null while choosing a file.
const preview = ref(null)
const busy = ref(false)
const error = ref(null)
const loadError = ref(null)

onMounted(async () => {
  const result = await store.loadIncluded()
  loadError.value = result.message
})

async function fileChosen(event) {
  const file = event.target.files[0]
  error.value = null
  text.value = file ? await file.text() : ''
  fromFile.value = Boolean(text.value)
}

function previewIncluded(catalog) {
  text.value = catalog.json
  fromFile.value = false
  return send(true)
}

async function send(dryRun) {
  busy.value = true
  error.value = null
  const result = await store.importFile(text.value, dryRun)
  busy.value = false
  if (!result.ok) {
    error.value = result.message
  } else if (result.data.imported) {
    emit('imported')
  } else {
    preview.value = result.data
  }
}

function back() {
  preview.value = null
  text.value = ''
  fromFile.value = false
  error.value = null
}
</script>

<template>
  <div v-if="!preview" class="grid gap-3">
    <section>
      <h3 class="text-sm font-medium text-slate-700">Mitgelieferte Lehrpläne</h3>
      <p v-if="loadError" class="mt-1 text-sm text-red-700" role="alert">{{ loadError }}</p>
      <p v-else-if="store.included === null" class="mt-1 text-sm text-slate-500">
        Wird geladen …
      </p>
      <ul v-else class="mt-1 divide-y divide-slate-200 rounded-lg border border-slate-200">
        <li
          v-for="catalog in store.included"
          :key="catalog.title + catalog.version"
          class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 px-3 py-2"
        >
          <div class="min-w-0 basis-60 grow">
            <p>{{ catalog.title }}</p>
            <p class="text-sm text-slate-600">{{ catalog.version }}</p>
          </div>
          <span v-if="catalog.imported" class="ml-auto text-sm text-slate-600">
            schon importiert
          </span>
          <BusyButton
            v-else
            class="ml-auto rounded-lg border border-slate-300 px-3 py-1 text-sm font-medium hover:bg-slate-100"
            :busy="busy && text === catalog.json"
            :aria-label="`Vorschau von ${catalog.title}`"
            @click="previewIncluded(catalog)"
          >
            Vorschau
          </BusyButton>
        </li>
      </ul>
    </section>
    <label class="block text-sm font-medium text-slate-700">
      Oder eigene Katalogdatei (JSON)
      <input
        type="file"
        accept=".json,application/json"
        class="mt-1 block w-full text-sm file:mr-3 file:rounded-lg file:border-0 file:bg-slate-100 file:px-3 file:py-2 file:font-medium"
        @change="fileChosen"
      />
    </label>
    <p v-if="error" class="text-sm text-red-700" role="alert">{{ error }}</p>
    <div class="mt-2 flex justify-end gap-2">
      <button
        type="button"
        class="rounded-lg px-4 py-2 font-medium text-slate-600 hover:bg-slate-100"
        @click="emit('cancel')"
      >
        Abbrechen
      </button>
      <BusyButton
        class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800"
        :busy="busy && fromFile"
        :disabled="!fromFile"
        @click="send(true)"
      >
        Vorschau der Datei
      </BusyButton>
    </div>
  </div>

  <div v-else class="grid gap-3">
    <div>
      <p class="font-semibold">{{ preview.catalog.title }}</p>
      <p class="text-sm text-slate-600">{{ preview.catalog.version }}</p>
      <p class="mt-1 text-sm" data-testid="catalog-summary">
        <strong>{{ preview.catalog.competency_count }}</strong> Kompetenzen in
        <strong>{{ preview.catalog.section_count }}</strong> Abschnitten
      </p>
    </div>

    <div
      v-if="preview.errors.length"
      class="rounded-lg bg-red-50 px-3 py-2 text-sm text-red-800"
      role="alert"
    >
      <p class="font-medium">Der Katalog lässt sich nicht importieren:</p>
      <ul class="mt-1 max-h-40 list-disc overflow-y-auto pl-5">
        <li v-for="(message, index) in preview.errors" :key="index">{{ message }}</li>
      </ul>
    </div>

    <div class="max-h-[45dvh] overflow-auto rounded-lg border border-slate-200 p-3 text-sm">
      <CatalogTree :sections="preview.catalog.sections" :level="3" />
    </div>

    <p v-if="error" class="text-sm text-red-700" role="alert">{{ error }}</p>
    <div class="mt-2 flex justify-end gap-2">
      <button
        type="button"
        class="rounded-lg px-4 py-2 font-medium text-slate-600 hover:bg-slate-100"
        @click="back"
      >
        Zurück
      </button>
      <BusyButton
        class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800"
        :busy="busy"
        :disabled="preview.errors.length > 0"
        @click="send(false)"
      >
        Importieren
      </BusyButton>
    </div>
  </div>
</template>
