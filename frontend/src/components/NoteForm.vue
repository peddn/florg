<script setup>
// Writes or changes a note (concept B8). Used in windows, which start it
// fresh every time.
import { reactive } from 'vue'

import { fullName, today } from '../format'
import BusyButton from './BusyButton.vue'

const props = defineProps({
  // The note to change, or null for a new one.
  note: { type: Object, default: null },
  // Students to choose from. Without them, the student is settled.
  students: { type: Array, default: null },
  // Whether the date can be chosen. In a block it is that of the block.
  dated: { type: Boolean, default: false },
  busy: { type: Boolean, default: false },
  error: { type: String, default: null },
})
// `submit` carries { student_id, date, text }.
const emit = defineEmits(['submit', 'cancel'])

const form = reactive({
  student_id: null,
  date: props.note?.date ?? today(),
  text: props.note?.text ?? '',
})
</script>

<template>
  <form class="grid grid-cols-1 gap-4" @submit.prevent="emit('submit', { ...form })">
    <label v-if="students" class="block text-sm font-medium text-slate-700">
      Schüler
      <select
        v-model="form.student_id"
        required
        class="mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-base"
      >
        <option :value="null" disabled>Bitte wählen</option>
        <option v-for="student in students" :key="student.id" :value="student.id">
          {{ fullName(student) }}
        </option>
      </select>
    </label>
    <label v-if="dated" class="block text-sm font-medium text-slate-700">
      Datum
      <input
        v-model="form.date"
        type="date"
        required
        :max="today()"
        class="mt-1 block rounded-lg border border-slate-300 px-3 py-2 text-base"
      />
    </label>
    <label class="block text-sm font-medium text-slate-700">
      Notiz
      <textarea
        v-model.trim="form.text"
        rows="4"
        required
        maxlength="2000"
        class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
      />
    </label>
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
        type="submit"
        class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800"
        :busy="busy"
      >
        Speichern
      </BusyButton>
    </div>
  </form>
</template>
