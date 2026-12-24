<script setup>
import { reactive } from 'vue'

import { formatDate } from '../format'
import BusyButton from './BusyButton.vue'

const props = defineProps({
  // The timetable to change, or null for a new one.
  timetable: { type: Object, default: null },
  // Existing timetables a new one can start from.
  sources: { type: Array, default: () => [] },
  // The school year, for its first and last day.
  year: { type: Object, required: true },
  // Mondays of all school weeks.
  schoolWeeks: { type: Array, required: true },
  busy: { type: Boolean, default: false },
  error: { type: String, default: null },
})
const emit = defineEmits(['submit', 'cancel'])

// A new timetable usually changes little, so it starts from the latest one.
const template = props.timetable ?? props.sources[props.sources.length - 1] ?? null

const form = reactive({
  name: props.timetable?.name ?? '',
  // The first timetable of a school year starts with it.
  valid_from: props.timetable?.valid_from ?? (template ? '' : props.year.start_date),
  copy_from_id: props.timetable ? null : (template?.id ?? null),
  alternating: template?.cycle_length === 2,
  cycle_anchor_date: template?.cycle_anchor_date ?? props.schoolWeeks[0] ?? null,
})

// The cycle belongs to the lessons that are taken over.
function sourceChanged() {
  const source = props.sources.find((table) => table.id === form.copy_from_id)
  if (source) {
    form.alternating = source.cycle_length === 2
    form.cycle_anchor_date = source.cycle_anchor_date ?? form.cycle_anchor_date
  }
}

function submit() {
  const input = {
    name: form.name,
    valid_from: form.valid_from,
    cycle_length: form.alternating ? 2 : 1,
    cycle_anchor_date: form.alternating ? form.cycle_anchor_date : null,
  }
  emit('submit', props.timetable ? input : { ...input, copy_from_id: form.copy_from_id })
}
</script>

<template>
  <form class="grid gap-3" @submit.prevent="submit">
    <div class="grid gap-3 sm:grid-cols-2">
      <label class="block text-sm font-medium text-slate-700">
        Name
        <input
          v-model.trim="form.name"
          type="text"
          required
          maxlength="100"
          placeholder="z. B. 2. Halbjahr"
          class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
        />
      </label>
      <label class="block text-sm font-medium text-slate-700">
        Gilt ab
        <input
          v-model="form.valid_from"
          type="date"
          required
          :min="year.start_date"
          :max="year.end_date"
          class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
        />
      </label>
    </div>
    <label v-if="!timetable && sources.length > 0" class="block text-sm font-medium text-slate-700">
      Stunden übernehmen aus
      <select
        v-model="form.copy_from_id"
        class="mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-base"
        @change="sourceChanged"
      >
        <option v-for="source in sources" :key="source.id" :value="source.id">
          {{ source.name }}
        </option>
        <option :value="null">Leer beginnen</option>
      </select>
    </label>
    <label class="flex items-center gap-2 text-sm font-medium text-slate-700">
      <input v-model="form.alternating" type="checkbox" class="size-4 accent-teal-700" />
      A- und B-Woche wechseln sich ab
    </label>
    <label v-if="form.alternating" class="block text-sm font-medium text-slate-700">
      Eine A-Woche ist die Woche ab
      <select
        v-model="form.cycle_anchor_date"
        required
        class="mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-base"
      >
        <option v-for="week in schoolWeeks" :key="week" :value="week">{{ formatDate(week) }}</option>
      </select>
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
        type="submit"
        class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800"
        :busy="busy"
      >
        {{ timetable ? 'Speichern' : 'Anlegen' }}
      </BusyButton>
    </div>
  </form>
</template>
