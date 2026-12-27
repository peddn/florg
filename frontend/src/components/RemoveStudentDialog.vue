<script setup>
// Asks before a student is removed. A student of several school years can
// be removed from this one only or be deleted completely (concept P6, P8).
// Rendered only while it is open, so it starts fresh every time.
import { computed, onMounted, ref } from 'vue'

import { countOf, fullName } from '../format'
import { useStudentsStore } from '../stores/students'
import ConfirmDialog from './ConfirmDialog.vue'

const props = defineProps({
  student: { type: Object, required: true },
  yearName: { type: String, default: '' },
  busy: { type: Boolean, default: false },
  error: { type: String, default: null },
})
// `confirm` tells whether to delete the student completely.
const emit = defineEmits(['confirm', 'cancel'])

const store = useStudentsStore()

// What a complete deletion covers. `null` until loaded.
const extent = ref(null)
const loadError = ref(null)
const choice = ref('year')

const severalYears = computed(() => (extent.value?.school_years.length ?? 0) > 1)
const completely = computed(() => !severalYears.value || choice.value === 'all')

const message = computed(() => {
  const name = `„${fullName(props.student)}“`
  if (extent.value === null) {
    return name
  }
  return severalYears.value
    ? `${name} steht in mehreren Schuljahren. Was soll geschehen?`
    : `${name} steht nur im Schuljahr ${props.yearName} und wird vollständig gelöscht.`
})

const details = computed(() => {
  const {
    school_years: years,
    learning_groups: groups,
    absences,
    observations,
    notes,
    report_texts: reportTexts,
  } = extent.value
  return [
    `${years.length === 1 ? 'Eintrag im Schuljahr' : 'Einträge in den Schuljahren'} ${years.join(', ')}`,
    `Mitgliedschaft in ${countOf(groups, 'Lerngruppe', 'Lerngruppen')}`,
    countOf(absences, 'Fehlzeit', 'Fehlzeiten'),
    countOf(observations, 'Beobachtung mit Sternen', 'Beobachtungen mit Sternen'),
    countOf(notes, 'Notiz', 'Notizen'),
    countOf(reportTexts, 'Zeugnistext', 'Zeugnistexte'),
  ]
})

onMounted(async () => {
  const result = await store.deletionExtent(props.student.id)
  extent.value = result.data
  loadError.value = result.message
})
</script>

<template>
  <ConfirmDialog
    open
    title="Schüler entfernen?"
    :message="message"
    :confirm-label="completely ? 'Vollständig löschen' : 'Entfernen'"
    :busy="busy"
    :disabled="!extent || !!loadError"
    :error="error ?? loadError"
    @confirm="emit('confirm', completely)"
    @update:open="emit('cancel')"
  >
    <p v-if="!extent && !loadError" class="mt-3 text-slate-500">Wird geladen …</p>
    <template v-else-if="!loadError">
      <fieldset v-if="severalYears" class="mt-3 grid gap-2" :disabled="busy">
        <legend class="sr-only">Umfang</legend>
        <label class="flex gap-2 rounded-lg border border-slate-300 p-3">
          <input v-model="choice" type="radio" value="year" class="mt-1 self-start" />
          <span>
            <span class="font-medium">Nur aus {{ yearName }} entfernen</span>
            <span class="block text-sm text-slate-600">
              Auch aus den Lerngruppen dieses Schuljahres. Die anderen Schuljahre bleiben.
            </span>
          </span>
        </label>
        <label class="flex gap-2 rounded-lg border border-slate-300 p-3">
          <input v-model="choice" type="radio" value="all" class="mt-1 self-start" />
          <span>
            <span class="font-medium">Vollständig löschen</span>
            <span class="block text-sm text-slate-600">Mit allen Daten aus allen Schuljahren.</span>
          </span>
        </label>
      </fieldset>
      <div v-if="completely" class="mt-3 rounded-lg bg-red-50 px-3 py-2 text-sm text-red-900">
        <p class="font-medium">Gelöscht wird:</p>
        <ul class="list-disc pl-5" data-testid="deletion-extent">
          <li v-for="line in details" :key="line">{{ line }}</li>
        </ul>
        <p class="mt-1">Das lässt sich nicht rückgängig machen.</p>
      </div>
    </template>
  </ConfirmDialog>
</template>
