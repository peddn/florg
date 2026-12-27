<script setup>
import BusyButton from './BusyButton.vue'
import { reactive } from 'vue'

const props = defineProps({
  // { name, start_date, end_date, first_term_end? } to start from.
  initial: { type: Object, required: true },
  submitLabel: { type: String, required: true },
  busy: { type: Boolean, default: false },
  error: { type: String, default: null },
})
const emit = defineEmits(['submit', 'cancel'])

const form = reactive({
  name: props.initial.name,
  start_date: props.initial.start_date,
  end_date: props.initial.end_date,
  first_term_end: props.initial.first_term_end ?? '',
})

// Lets the parent fill in the values of a template.
defineExpose({
  fill({ name, start_date, end_date }) {
    Object.assign(form, { name, start_date, end_date, first_term_end: '' })
  },
})

// Without a date the backend picks the usual one.
function submit() {
  emit('submit', { ...form, first_term_end: form.first_term_end || null })
}
</script>

<template>
  <form class="grid gap-3" @submit.prevent="submit">
    <label class="block text-sm font-medium text-slate-700">
      Name
      <input
        v-model.trim="form.name"
        type="text"
        required
        maxlength="100"
        placeholder="z. B. 2026/27"
        class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
      />
    </label>
    <div class="grid gap-3 sm:grid-cols-2">
      <label class="block text-sm font-medium text-slate-700">
        Erster Schultag
        <input
          v-model="form.start_date"
          type="date"
          required
          class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
        />
      </label>
      <label class="block text-sm font-medium text-slate-700">
        Letzter Schultag
        <input
          v-model="form.end_date"
          type="date"
          required
          :min="form.start_date"
          class="mt-1 w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
        />
      </label>
    </div>
    <label class="block text-sm font-medium text-slate-700">
      Ende des ersten Halbjahres
      <input
        v-model="form.first_term_end"
        type="date"
        :min="form.start_date"
        :max="form.end_date"
        class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-base sm:w-1/2"
      />
      <span class="mt-1 block font-normal text-slate-600">
        Gilt für Zwischenzeugnisse. Leer nimmt florg den Freitag der zweiten vollen
        Unterrichtswoche im Februar.
      </span>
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
        {{ submitLabel }}
      </BusyButton>
    </div>
  </form>
</template>
