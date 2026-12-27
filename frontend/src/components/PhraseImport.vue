<script setup>
// Reads phrases from a file or takes those of florg, shows what an import
// would do, and imports them (concept, S14).
import { computed, onMounted, ref } from 'vue'

import { LEVEL_LABELS, countOf } from '../format'
import { usePhrasesStore } from '../stores/phrases'
import BusyButton from './BusyButton.vue'

const emit = defineEmits(['imported', 'cancel'])

const store = usePhrasesStore()

// The content of the chosen file or of the phrases of florg.
const text = ref('')
// Whether the text comes from the file input.
const fromFile = ref(false)
// The answer of the backend to a dry run, or null while choosing a file.
const preview = ref(null)
// Indexes of the conflicts in which the phrase of the file wins.
const replace = ref([])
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

function previewIncluded(phrases) {
  text.value = phrases.json
  fromFile.value = false
  return send(true)
}

const allReplaced = computed(
  () => replace.value.length === preview.value?.conflicts.length,
)

function toggleAll() {
  replace.value = allReplaced.value ? [] : preview.value.conflicts.map(({ index }) => index)
}

const importCount = computed(() => (preview.value?.new_count ?? 0) + replace.value.length)

async function send(dryRun) {
  busy.value = true
  error.value = null
  const count = importCount.value
  const result = await store.importFile(text.value, dryRun, dryRun ? [] : replace.value)
  busy.value = false
  if (!result.ok) {
    error.value = result.message
  } else if (result.data.imported) {
    emit('imported', count)
  } else {
    preview.value = result.data
  }
}

function back() {
  preview.value = null
  replace.value = []
  text.value = ''
  fromFile.value = false
  error.value = null
}
</script>

<template>
  <div v-if="!preview" class="grid gap-3">
    <section>
      <h3 class="text-sm font-medium text-slate-700">Mitgelieferte Zeugnissätze</h3>
      <p v-if="loadError" class="mt-1 text-sm text-red-700" role="alert">{{ loadError }}</p>
      <p v-else-if="store.included === null" class="mt-1 text-sm text-slate-500">
        Wird geladen …
      </p>
      <ul v-else class="mt-1 divide-y divide-slate-200 rounded-lg border border-slate-200">
        <li
          v-for="phrases in store.included"
          :key="phrases.title + phrases.version"
          class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 px-3 py-2"
        >
          <div class="min-w-0 basis-60 grow">
            <p>{{ phrases.title }}</p>
            <p class="text-sm text-slate-600">
              {{ phrases.version }} · {{ countOf(phrases.phrase_count, 'Satz', 'Sätze') }}
            </p>
          </div>
          <span v-if="!phrases.catalog_exists" class="ml-auto text-sm text-slate-600">
            Lehrplan fehlt
          </span>
          <BusyButton
            v-else
            class="ml-auto rounded-lg border border-slate-300 px-3 py-1 text-sm font-medium hover:bg-slate-100"
            :busy="busy && text === phrases.json"
            :aria-label="`Vorschau der Sätze zu ${phrases.title}`"
            @click="previewIncluded(phrases)"
          >
            Vorschau
          </BusyButton>
        </li>
      </ul>
    </section>
    <label class="block text-sm font-medium text-slate-700">
      Oder eigene Datei mit Zeugnissätzen (JSON)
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

  <form v-else class="grid gap-3" @submit.prevent="send(false)">
    <div
      v-if="preview.errors.length"
      class="rounded-lg bg-red-50 px-3 py-2 text-sm text-red-800"
      role="alert"
    >
      <p class="font-medium">Die Datei lässt sich nicht importieren:</p>
      <ul class="mt-1 max-h-60 list-disc overflow-y-auto pl-5">
        <li v-for="(message, index) in preview.errors" :key="index">{{ message }}</li>
      </ul>
    </div>
    <template v-else>
      <ul class="list-disc pl-5" data-testid="import-summary">
        <li>
          <strong>{{ countOf(preview.new_count, 'Satz', 'Sätze') }}</strong> für leere Stellen
        </li>
        <li v-if="preview.same_count">
          {{ countOf(preview.same_count, 'Satz ist', 'Sätze sind') }} schon vorhanden
        </li>
        <li v-if="preview.conflicts.length">
          {{ countOf(preview.conflicts.length, 'Satz weicht', 'Sätze weichen') }} von deinen ab
        </li>
      </ul>

      <div
        v-if="preview.skipped_count"
        class="rounded-lg bg-amber-50 px-3 py-2 text-sm text-amber-900"
        role="status"
      >
        <p class="font-medium">
          {{ countOf(preview.skipped_count, 'Satz wird', 'Sätze werden') }} nicht importiert:
        </p>
        <ul class="list-disc pl-5">
          <li v-for="catalog in preview.missing_catalogs" :key="catalog.title + catalog.version">
            Der Lehrplan „{{ catalog.title }}“, {{ catalog.version }} fehlt. Importiere ihn zuerst
            unter
            <RouterLink :to="{ name: 'catalogs' }" class="underline">Kataloge</RouterLink>.
          </li>
          <li v-for="number in preview.missing_sections" :key="number">
            Abschnitt {{ number }} gibt es im Lehrplan nicht.
          </li>
        </ul>
      </div>

      <div
        v-if="preview.new_report_types.length || preview.new_own_sections.length"
        class="rounded-lg bg-slate-50 px-3 py-2 text-sm text-slate-700"
        data-testid="import-creates"
      >
        <p class="font-medium">Wird neu angelegt</p>
        <ul class="max-h-32 list-disc overflow-y-auto pl-5">
          <li v-for="name in preview.new_report_types" :key="name">Zeugnisart „{{ name }}“</li>
          <li v-for="title in preview.new_own_sections" :key="title">
            Eigener Abschnitt „{{ title }}“
          </li>
        </ul>
      </div>

      <fieldset v-if="preview.conflicts.length" :disabled="busy">
        <legend class="font-medium">Abweichende Sätze</legend>
        <p class="text-sm text-slate-600">
          Deine Sätze bleiben. Kreuze an, welche du durch den Satz der Datei ersetzen willst.
        </p>
        <button
          v-if="preview.conflicts.length > 1"
          type="button"
          class="mt-1 -ml-2 rounded-lg px-2 py-1 text-sm font-medium text-teal-800 hover:bg-teal-50"
          @click="toggleAll"
        >
          {{ allReplaced ? 'Alle Häkchen entfernen' : 'Alle ankreuzen' }}
        </button>
        <ul
          class="mt-2 max-h-[45dvh] divide-y divide-slate-200 overflow-auto rounded-lg border border-slate-200"
        >
          <li v-for="conflict in preview.conflicts" :key="conflict.index">
            <label
              class="flex cursor-pointer items-start gap-3 px-3 py-2 hover:bg-slate-50"
              data-testid="conflict"
            >
              <input
                v-model="replace"
                type="checkbox"
                :value="conflict.index"
                class="mt-1 size-4 shrink-0 accent-teal-700"
              />
              <span class="min-w-0 grow wrap-anywhere">
                <span class="block text-sm text-slate-600">
                  {{ conflict.report_type }} · {{ conflict.section }} ·
                  {{ LEVEL_LABELS[conflict.level - 1] }}
                </span>
                <span class="mt-1 grid gap-x-3 sm:grid-cols-[4rem_1fr]">
                  <span class="text-sm text-slate-500 sm:pt-0.5">Deiner</span>
                  <span>{{ conflict.current }}</span>
                  <span class="text-sm text-slate-500 sm:pt-0.5">Datei</span>
                  <span>{{ conflict.new }}</span>
                </span>
              </span>
            </label>
          </li>
        </ul>
      </fieldset>
    </template>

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
        type="submit"
        class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800"
        :busy="busy"
        :disabled="importCount === 0"
      >
        {{ importCount ? `${countOf(importCount, 'Satz', 'Sätze')} importieren` : 'Importieren' }}
      </BusyButton>
    </div>
  </form>
</template>
