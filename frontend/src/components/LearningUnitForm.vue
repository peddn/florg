<script setup>
import { reactive } from 'vue'

import { LEARNING_UNIT_KINDS } from '../format'
import BusyButton from './BusyButton.vue'

const props = defineProps({
  // The learning unit to change, or null for a new one.
  unit: { type: Object, default: null },
  // All topic areas, for the selection.
  topicAreas: { type: Array, required: true },
  busy: { type: Boolean, default: false },
  error: { type: String, default: null },
})
const emit = defineEmits(['submit', 'cancel'])

const form = reactive({
  name: props.unit?.name ?? '',
  topic_area_id: props.unit?.topic_area_id ?? null,
  kind: props.unit?.kind ?? 'workpiece',
  lesson_quota: props.unit?.lesson_quota ?? null,
  description: props.unit?.description ?? '',
})
</script>

<template>
  <p v-if="topicAreas.length === 0" class="text-slate-700">
    Eine Lerneinheit braucht einen Themenbereich. Lege zuerst unter
    <RouterLink :to="{ name: 'topicAreas' }" class="text-teal-800 underline"
      >Themenbereiche</RouterLink
    >
    einen an, zum Beispiel „Holz“.
  </p>
  <form v-else class="grid gap-3" @submit.prevent="emit('submit', { ...form })">
    <label class="block text-sm font-medium text-slate-700">
      Name
      <input
        v-model.trim="form.name"
        type="text"
        required
        maxlength="100"
        placeholder="z. B. Schlüsselbrett"
        class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
      />
    </label>
    <div class="grid gap-3 sm:grid-cols-[1fr_13rem_5.5rem]">
      <label class="block text-sm font-medium text-slate-700">
        Themenbereich
        <select
          v-model="form.topic_area_id"
          required
          class="mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-base"
        >
          <option :value="null" disabled>Bitte wählen</option>
          <option v-for="area in topicAreas" :key="area.id" :value="area.id">
            {{ area.name }}
          </option>
        </select>
      </label>
      <label class="block text-sm font-medium text-slate-700">
        Art
        <select
          v-model="form.kind"
          class="mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-base"
        >
          <option v-for="kind in LEARNING_UNIT_KINDS" :key="kind.value" :value="kind.value">
            {{ kind.label }}
          </option>
        </select>
      </label>
      <label class="block text-sm font-medium text-slate-700">
        Stunden
        <input
          v-model.number="form.lesson_quota"
          type="number"
          required
          min="1"
          max="500"
          step="1"
          class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
        />
      </label>
    </div>
    <label class="block text-sm font-medium text-slate-700">
      Beschreibung (optional)
      <textarea
        v-model="form.description"
        rows="3"
        maxlength="2000"
        placeholder="z. B. Bohren, Massivholz"
        class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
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
        type="submit"
        class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800"
        :busy="busy"
      >
        {{ unit ? 'Speichern' : 'Anlegen' }}
      </BusyButton>
    </div>
  </form>
</template>
