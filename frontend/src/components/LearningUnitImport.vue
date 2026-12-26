<script setup>
// Reads learning units from a file, shows what an import would do, and adds
// the chosen ones to the open annual plan (concept, J7).
import { computed, ref } from 'vue'

import { countOf } from '../format'
import { useAnnualPlanStore } from '../stores/annualPlan'
import BusyButton from './BusyButton.vue'
import LearningUnitChoice from './LearningUnitChoice.vue'

const emit = defineEmits(['imported', 'cancel'])

const store = useAnnualPlanStore()

const text = ref('')
// The learning units of the file, or null while choosing a file. Their ids
// are their places in the file.
const units = ref(null)
const errors = ref([])
const chosen = ref([])
const busy = ref(false)
const error = ref(null)

async function fileChosen(event) {
  const file = event.target.files[0]
  error.value = null
  text.value = file ? await file.text() : ''
}

async function send(dryRun) {
  busy.value = true
  error.value = null
  const result = await store.importUnits(text.value, dryRun, dryRun ? [] : chosen.value)
  busy.value = false
  if (!result.ok) {
    error.value = result.message
  } else if (result.data.plan) {
    emit('imported')
  } else {
    units.value = result.data.units.map((unit, id) => ({ ...unit, id }))
    errors.value = result.data.errors
    chosen.value = units.value
      .filter((unit) => !store.presentNames.has(unit.name.toLowerCase()))
      .map((unit) => unit.id)
  }
}

function back() {
  units.value = null
  text.value = ''
  error.value = null
}

const chosenUnits = computed(() => units.value.filter((unit) => chosen.value.includes(unit.id)))

// Case does not matter, as in the backend.
function uniqueNames(names) {
  const found = new Map()
  for (const name of names) {
    const key = name.toLowerCase()
    found.set(key, found.get(key) ?? name)
  }
  return [...found.values()]
}

// What the import of the chosen units creates besides them, each once.
const newTopicAreas = computed(() =>
  uniqueNames(
    chosenUnits.value.filter((unit) => unit.new_topic_area).map((unit) => unit.topic_area_name),
  ),
)
const newTechniques = computed(() =>
  uniqueNames(chosenUnits.value.flatMap((unit) => unit.new_techniques)),
)
const newOwnCompetencies = computed(() => {
  const found = new Map()
  for (const own of chosenUnits.value.flatMap((unit) => unit.new_own_competencies)) {
    const key = JSON.stringify([own.section.trim().toLowerCase(), own.text.trim()])
    found.set(key, found.get(key) ?? own)
  }
  return [...found.values()]
})

// Curricula of the file that are not imported here.
const missingCatalogs = computed(() => {
  const missing = units.value.flatMap((unit) => unit.missing)
  return [
    ...new Set(
      missing
        .filter((competency) => !competency.catalog_exists)
        .map((competency) => `„${competency.catalog_title}“, ${competency.catalog_version}`),
    ),
  ]
})
</script>

<template>
  <div v-if="!units" class="grid gap-3">
    <label class="block text-sm font-medium text-slate-700">
      Datei mit Lerneinheiten (JSON)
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
        :busy="busy"
        :disabled="!text"
        @click="send(true)"
      >
        Vorschau
      </BusyButton>
    </div>
  </div>

  <form v-else class="grid gap-3" @submit.prevent="send(false)">
    <div
      v-if="errors.length"
      class="rounded-lg bg-red-50 px-3 py-2 text-sm text-red-800"
      role="alert"
    >
      <p class="font-medium">Die Datei lässt sich nicht importieren:</p>
      <ul class="mt-1 max-h-60 list-disc overflow-y-auto pl-5">
        <li v-for="(message, index) in errors" :key="index">{{ message }}</li>
      </ul>
    </div>
    <template v-else>
      <div
        v-if="missingCatalogs.length"
        class="rounded-lg bg-amber-50 px-3 py-2 text-sm text-amber-900"
        role="status"
      >
        <p>Diese Lehrpläne fehlen in deinem florg:</p>
        <ul class="list-disc pl-5">
          <li v-for="catalog in missingCatalogs" :key="catalog">{{ catalog }}</li>
        </ul>
        <p class="mt-1">
          Importiere sie zuerst unter
          <RouterLink :to="{ name: 'catalogs' }" class="underline">Kataloge</RouterLink>, sonst
          fehlen den Lerneinheiten diese Kompetenzen.
        </p>
      </div>
      <LearningUnitChoice
        v-model="chosen"
        :units="units"
        :present-names="store.presentNames"
        :busy="busy"
      >
        <template #note="{ unit }">
          <span v-if="unit.missing.length" class="block text-sm font-medium text-amber-800">
            {{ countOf(unit.missing.length, 'Kompetenz wird', 'Kompetenzen werden') }} nicht
            importiert
          </span>
          <template v-for="(competency, index) in unit.missing" :key="index">
            <span v-if="competency.catalog_exists" class="block text-sm text-slate-600">
              Nicht im Lehrplan gefunden: „{{ competency.text }}“
            </span>
          </template>
        </template>
      </LearningUnitChoice>
      <div
        v-if="newTopicAreas.length || newTechniques.length || newOwnCompetencies.length"
        class="rounded-lg bg-slate-50 px-3 py-2 text-sm text-slate-700"
        data-testid="import-creates"
      >
        <p class="font-medium">Wird neu angelegt</p>
        <ul class="max-h-32 list-disc overflow-y-auto pl-5">
          <li v-for="name in newTopicAreas" :key="name">Themenbereich „{{ name }}“</li>
          <li v-for="name in newTechniques" :key="name">Arbeitstechnik „{{ name }}“</li>
          <li v-for="(own, index) in newOwnCompetencies" :key="index">
            Eigene Kompetenz „{{ own.text }}“ ({{ own.section }})
          </li>
        </ul>
      </div>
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
        :disabled="errors.length > 0 || chosen.length === 0"
      >
        Importieren
      </BusyButton>
    </div>
  </form>
</template>
