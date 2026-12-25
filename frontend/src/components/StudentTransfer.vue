<script setup>
// Takes students over from another school year, one class at a time
// (concept Z9a). The window stays open for the next class.
import { computed, ref, watch } from 'vue'

import { useSchoolClassesStore } from '../stores/masterData'
import { useSchoolYearsStore } from '../stores/schoolYears'
import { useStudentsStore } from '../stores/students'
import NoticeMessage from './NoticeMessage.vue'
import StudentPicker from './StudentPicker.vue'

const emit = defineEmits(['cancel'])

const store = useStudentsStore()
const classes = useSchoolClassesStore()
const schoolYears = useSchoolYearsStore()

// Latest first, like the menu.
const otherYears = computed(() =>
  (schoolYears.list ?? []).filter((year) => year.id !== store.yearId),
)

// Usually students come from the school year before.
function previousYear() {
  const start = schoolYears.list?.find((year) => year.id === store.yearId)?.start_date
  return otherYears.value.find((year) => year.start_date < start) ?? otherYears.value[0]
}

const sourceId = ref(previousYear()?.id ?? null)
// Students of the chosen school year. `null` until loaded.
const source = ref(null)
const loadError = ref(null)

// Class in the new school year: '' (not chosen yet), 'none' or an id.
const target = ref('')
const busy = ref(false)
const error = ref(null)
const notice = ref(null)

const sourceName = computed(
  () => otherYears.value.find((year) => year.id === sourceId.value)?.name,
)

const candidates = computed(() => {
  const present = new Set((store.list ?? []).map((student) => student.id))
  return (source.value ?? []).filter((student) => !present.has(student.id))
})

watch(
  sourceId,
  async (id) => {
    source.value = null
    loadError.value = null
    error.value = null
    if (id === null) {
      return
    }
    const result = await store.listOf(id)
    // Ignore an answer that arrives after another choice.
    if (id !== sourceId.value) {
      return
    }
    if (result.ok) {
      source.value = result.data
    } else {
      loadError.value = result.message
    }
  },
  { immediate: true },
)

async function transfer(studentIds) {
  const classId = target.value === 'none' ? null : target.value
  const className = classes.list?.find((entry) => entry.id === classId)?.name
  busy.value = true
  error.value = null
  notice.value = null
  const result = await store.transfer(studentIds, classId)
  busy.value = false
  if (!result.ok) {
    error.value = result.message
    return
  }
  notice.value = `${result.data.transferred} Schüler übernommen, ${className ? `Klasse ${className}` : 'ohne Klasse'}.`
  // The next students usually get another class.
  target.value = ''
}
</script>

<template>
  <p v-if="otherYears.length === 0" class="text-slate-700">
    Es gibt noch kein anderes Schuljahr.
  </p>
  <div v-else class="grid gap-3">
    <label class="block text-sm font-medium text-slate-700">
      Aus dem Schuljahr
      <select
        v-model="sourceId"
        :disabled="busy"
        class="mt-1 block rounded-lg border border-slate-300 bg-white px-3 py-2 text-base"
      >
        <option v-for="year in otherYears" :key="year.id" :value="year.id">{{ year.name }}</option>
      </select>
    </label>

    <NoticeMessage v-model="notice" />

    <p v-if="loadError" class="text-red-700" role="alert">{{ loadError }}</p>
    <p v-else-if="source === null || store.list === null" class="text-slate-500">
      Wird geladen …
    </p>
    <StudentPicker
      v-else
      :key="sourceId"
      :candidates="candidates"
      :empty-text="
        source.length === 0
          ? `Im Schuljahr ${sourceName} gibt es keine Schüler.`
          : `Alle Schüler aus ${sourceName} sind schon in diesem Schuljahr.`
      "
      submit-label="Übernehmen"
      cancel-label="Schließen"
      :incomplete="target === ''"
      :busy="busy"
      :error="error"
      @submit="transfer"
      @cancel="emit('cancel')"
    >
      <label class="block text-sm font-medium text-slate-700">
        Neue Klasse der Ausgewählten
        <select
          v-model="target"
          class="mt-1 block rounded-lg border border-slate-300 bg-white px-3 py-2 text-base"
        >
          <option value="" disabled>bitte wählen</option>
          <option v-for="entry in classes.list ?? []" :key="entry.id" :value="entry.id">
            {{ entry.name }}
          </option>
          <option value="none">ohne Klasse</option>
        </select>
        <span class="mt-1 block font-normal text-slate-500">
          Fehlt eine Klasse, lege sie zuerst unter „Klassen“ an.
        </span>
      </label>
    </StudentPicker>
  </div>
</template>
