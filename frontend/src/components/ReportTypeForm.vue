<script setup>
import { reactive } from 'vue'

import { REPORT_PERIODS } from '../format'
import BusyButton from './BusyButton.vue'

const props = defineProps({
  // The report type to change, or null for a new one.
  type: { type: Object, default: null },
  busy: { type: Boolean, default: false },
  error: { type: String, default: null },
})
const emit = defineEmits(['submit', 'cancel'])

const form = reactive({
  name: props.type?.name ?? '',
  period: props.type?.period ?? 'school_year',
  sentence_count: props.type?.sentence_count ?? 6,
  min_observations: props.type?.min_observations ?? 3,
})
</script>

<template>
  <form class="grid gap-3" @submit.prevent="emit('submit', { ...form })">
    <label class="block text-sm font-medium text-slate-700">
      Name
      <input
        v-model.trim="form.name"
        type="text"
        required
        maxlength="100"
        placeholder="z. B. Jahreszeugnis"
        class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
      />
    </label>
    <label class="block text-sm font-medium text-slate-700">
      Bewertungen aus dem Zeitraum
      <select
        v-model="form.period"
        class="mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-base"
      >
        <option v-for="period in REPORT_PERIODS" :key="period.value" :value="period.value">
          {{ period.label }}
        </option>
      </select>
    </label>
    <div class="grid gap-3 sm:grid-cols-2">
      <label class="block text-sm font-medium text-slate-700">
        Sätze im Zeugnis
        <input
          v-model.number="form.sentence_count"
          type="number"
          required
          min="1"
          max="20"
          class="mt-1 block w-24 rounded-lg border border-slate-300 px-3 py-2 text-base"
        />
      </label>
      <label class="block text-sm font-medium text-slate-700">
        Mindestens so viele Bewertungen
        <input
          v-model.number="form.min_observations"
          type="number"
          required
          min="1"
          max="50"
          class="mt-1 block w-24 rounded-lg border border-slate-300 px-3 py-2 text-base"
        />
      </label>
    </div>
    <p class="text-sm text-slate-600">
      Einen Abschnitt mit weniger Bewertungen schlägt florg im Zeugnis nicht vor.
    </p>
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
        {{ type ? 'Speichern' : 'Anlegen' }}
      </BusyButton>
    </div>
  </form>
</template>
