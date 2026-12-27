<script setup>
// Asks before a school year is deleted with everything in it. Shows how
// much that is and wants the name to be typed (concept P7, P8).
// Rendered only while it is open, so it starts fresh every time.
import { computed, onMounted, ref } from 'vue'

import { countOf } from '../format'
import { useSchoolYearsStore } from '../stores/schoolYears'
import ConfirmDialog from './ConfirmDialog.vue'

const props = defineProps({
  year: { type: Object, required: true },
  busy: { type: Boolean, default: false },
  error: { type: String, default: null },
})
// `confirm` carries the typed name.
const emit = defineEmits(['confirm', 'cancel'])

const store = useSchoolYearsStore()

// What the deletion covers. `null` until loaded.
const extent = ref(null)
const loadError = ref(null)
const typed = ref('')

const matches = computed(() => typed.value.trim() === props.year.name)
const ready = computed(() => extent.value !== null && matches.value)

const details = computed(() => {
  const counts = extent.value
  return [
    countOf(counts.students_deleted, 'Schüler', 'Schüler') + ' ohne anderes Schuljahr',
    countOf(counts.learning_groups, 'Lerngruppe', 'Lerngruppen'),
    countOf(counts.learning_units, 'Lerneinheit', 'Lerneinheiten'),
    countOf(counts.timetables, 'Stundenplan', 'Stundenpläne'),
    countOf(counts.lesson_blocks, 'Unterrichtsblock', 'Unterrichtsblöcke'),
    countOf(counts.lesson_records, 'Nachweis', 'Nachweise'),
    countOf(counts.absences, 'Fehlzeit', 'Fehlzeiten'),
    countOf(counts.observations, 'Beobachtung mit Sternen', 'Beobachtungen mit Sternen'),
    countOf(counts.notes, 'Notiz', 'Notizen'),
    countOf(counts.report_texts, 'Zeugnistext', 'Zeugnistexte'),
    countOf(counts.free_periods, 'unterrichtsfreie Zeit', 'unterrichtsfreie Zeiten'),
  ]
})

onMounted(async () => {
  const result = await store.deletionExtent(props.year.id)
  extent.value = result.data
  loadError.value = result.message
})

function submit() {
  if (ready.value && !props.busy) {
    emit('confirm', typed.value)
  }
}
</script>

<template>
  <ConfirmDialog
    open
    title="Schuljahr löschen?"
    :message="`Das Schuljahr ${year.name} wird mit allem gelöscht, was daran hängt.`"
    confirm-label="Endgültig löschen"
    :busy="busy"
    :disabled="!ready"
    :error="error ?? loadError"
    @confirm="submit"
    @update:open="emit('cancel')"
  >
    <p v-if="!extent && !loadError" class="mt-3 text-slate-500">Wird geladen …</p>
    <template v-else-if="!loadError">
      <div class="mt-3 rounded-lg bg-red-50 px-3 py-2 text-sm text-red-900">
        <p class="font-medium">Gelöscht werden:</p>
        <ul class="list-disc pl-5" data-testid="deletion-extent">
          <li v-for="line in details" :key="line">{{ line }}</li>
        </ul>
        <p class="mt-1">Das lässt sich nicht rückgängig machen.</p>
      </div>
      <p class="mt-3 text-sm text-slate-600">
        <template v-if="extent.students_kept > 0">
          {{ countOf(extent.students_kept, 'Schüler', 'Schüler') }} mit weiterem Schuljahr
          {{ extent.students_kept === 1 ? 'bleibt' : 'bleiben' }}.
        </template>
        Fächer, Klassen, Themenbereiche, Arbeitstechniken und Kataloge bleiben.
      </p>
      <form class="mt-3" @submit.prevent="submit">
        <label class="block text-sm font-medium text-slate-700">
          Zur Bestätigung „{{ year.name }}“ eingeben
          <input
            v-model="typed"
            type="text"
            autocomplete="off"
            :disabled="busy"
            class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
          />
        </label>
      </form>
    </template>
  </ConfirmDialog>
</template>
