<script setup>
// Creates a lesson block by hand.
import { computed, reactive } from 'vue'

import { LAST_PERIOD } from '../timetable'
import BusyButton from './BusyButton.vue'

defineProps({
  // First and last school day.
  min: { type: String, required: true },
  max: { type: String, required: true },
  busy: { type: Boolean, default: false },
  error: { type: String, default: null },
})
const emit = defineEmits(['submit', 'cancel'])

const form = reactive({ date: '', first_period: 1, last_period: 1 })

const lastChoices = computed(() =>
  Array.from({ length: LAST_PERIOD - form.first_period + 1 }, (_, i) => form.first_period + i),
)

function firstChanged() {
  form.last_period = Math.max(form.last_period, form.first_period)
}

function submit() {
  emit('submit', {
    date: form.date,
    first_period: form.first_period,
    duration: form.last_period - form.first_period + 1,
  })
}

const fieldClass =
  'mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-base'
</script>

<template>
  <form class="grid gap-3" @submit.prevent="submit">
    <div class="grid gap-3 sm:grid-cols-3">
      <label class="block text-sm font-medium text-slate-700">
        Tag
        <input v-model="form.date" type="date" required :min="min" :max="max" :class="fieldClass" />
      </label>
      <label class="block text-sm font-medium text-slate-700">
        Von
        <select v-model="form.first_period" :class="fieldClass" @change="firstChanged">
          <option v-for="period in LAST_PERIOD" :key="period" :value="period">
            {{ period }}. Stunde
          </option>
        </select>
      </label>
      <label class="block text-sm font-medium text-slate-700">
        Bis
        <select v-model="form.last_period" :class="fieldClass">
          <option v-for="period in lastChoices" :key="period" :value="period">
            {{ period }}. Stunde
          </option>
        </select>
      </label>
    </div>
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
        Anlegen
      </BusyButton>
    </div>
  </form>
</template>
