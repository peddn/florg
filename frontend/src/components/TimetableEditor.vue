<script setup>
// Fills in the lessons of a timetable: choose a learning group, then click
// the places. Everything is saved together.
import { ref } from 'vue'

import { groupColor, placeKey, toEntries, toPlaces } from '../timetable'
import BusyButton from './BusyButton.vue'
import TimetableGrid from './TimetableGrid.vue'

const props = defineProps({
  timetable: { type: Object, required: true },
  groups: { type: Array, required: true },
  busy: { type: Boolean, default: false },
  error: { type: String, default: null },
})
const emit = defineEmits(['submit', 'cancel'])

const places = ref(toPlaces(props.timetable.entries))
// The chosen learning group, or null to clear places.
const groupId = ref(props.groups[0]?.id ?? null)
const weeks = ref([1, 2])

const weekChoices = [
  { label: 'Jede Woche', weeks: [1, 2] },
  { label: 'Nur A', weeks: [1] },
  { label: 'Nur B', weeks: [2] },
]

// A second click on the same place clears it again.
function choose(weekday, period) {
  const key = placeKey(weekday, period)
  const place = { ...(places.value[key] ?? { 1: null, 2: null }) }
  const again = weeks.value.every((week) => place[week] === groupId.value)
  for (const week of weeks.value) {
    place[week] = again ? null : groupId.value
  }
  places.value = { ...places.value, [key]: place }
}

const choiceClass = 'rounded-lg border px-2.5 py-1.5 text-sm font-medium'
const chosenClass = 'border-teal-700 ring-2 ring-teal-700'
</script>

<template>
  <div class="grid gap-3">
    <div class="flex flex-wrap gap-2" role="group" aria-label="Lerngruppe">
      <button
        v-for="group in groups"
        :key="group.id"
        type="button"
        :class="[
          choiceClass,
          groupColor(groups, group.id),
          groupId === group.id ? chosenClass : 'border-transparent',
        ]"
        :aria-pressed="groupId === group.id"
        @click="groupId = group.id"
      >
        {{ group.name }}
      </button>
      <button
        type="button"
        :class="[choiceClass, groupId === null ? chosenClass : 'border-slate-300']"
        :aria-pressed="groupId === null"
        @click="groupId = null"
      >
        Frei
      </button>
    </div>
    <div
      v-if="timetable.cycle_length === 2"
      class="flex flex-wrap gap-2"
      role="group"
      aria-label="Woche"
    >
      <button
        v-for="choice in weekChoices"
        :key="choice.label"
        type="button"
        :class="[choiceClass, weeks.join() === choice.weeks.join() ? chosenClass : 'border-slate-300']"
        :aria-pressed="weeks.join() === choice.weeks.join()"
        @click="weeks = choice.weeks"
      >
        {{ choice.label }}
      </button>
    </div>

    <TimetableGrid :places="places" :groups="groups" editable @choose="choose" />

    <p v-if="error" class="text-sm text-red-700" role="alert">{{ error }}</p>
    <div class="flex justify-end gap-2">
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
        @click="emit('submit', toEntries(places))"
      >
        Speichern
      </BusyButton>
    </div>
  </div>
</template>
