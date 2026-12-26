<script setup>
import { computed, nextTick, onMounted, reactive, ref, useTemplateRef, watch } from 'vue'

import { LEARNING_UNIT_KINDS } from '../format'
import BusyButton from './BusyButton.vue'
import CompetencyPicker from './CompetencyPicker.vue'
import TabPanes from './TabPanes.vue'

const props = defineProps({
  // The learning unit to change, or null for a new one.
  unit: { type: Object, default: null },
  // All topic areas, for the selection.
  topicAreas: { type: Array, required: true },
  // All catalogs with their trees.
  catalogs: { type: Array, required: true },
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
  competency_ids: [...(props.unit?.competency_ids ?? [])],
})

// A new unit starts with the competencies of its topic area (J4). Choosing
// another topic area swaps them and keeps what was added by hand.
if (!props.unit) {
  const presetOf = (id) => props.topicAreas.find((area) => area.id === id)?.competency_ids ?? []
  watch(
    () => form.topic_area_id,
    (id, previousId) => {
      const previous = presetOf(previousId)
      const kept = form.competency_ids.filter((competency) => !previous.includes(competency))
      form.competency_ids = [...new Set([...kept, ...presetOf(id)])]
    },
  )
}

const tab = ref('general')
const tabs = computed(() => [
  { value: 'general', label: 'Allgemein' },
  { value: 'competencies', label: `Kompetenzen (${form.competency_ids.length})` },
])

const formElement = useTemplateRef('form-element')
const nameInput = useTemplateRef('name-input')

// Otherwise the focus would start on the first tab.
onMounted(() => nameInput.value?.focus())

// The browser can only point at a missing entry that is visible. All
// fields it checks are in the first tab.
async function submit() {
  if (!formElement.value.checkValidity()) {
    tab.value = 'general'
    await nextTick()
    formElement.value.reportValidity()
    return
  }
  emit('submit', { ...form })
}
</script>

<template>
  <p v-if="topicAreas.length === 0" class="text-slate-700">
    Eine Lerneinheit braucht einen Themenbereich. Lege zuerst unter
    <RouterLink :to="{ name: 'topicAreas' }" class="text-teal-800 underline"
      >Themenbereiche</RouterLink
    >
    einen an, zum Beispiel „Holz“.
  </p>
  <form v-else ref="form-element" class="grid gap-3" novalidate @submit.prevent="submit">
    <TabPanes v-model="tab" :tabs="tabs" label="Lerneinheit">
      <template #general>
        <div class="grid gap-3">
          <label class="block text-sm font-medium text-slate-700">
            Name
            <input
              ref="name-input"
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
              rows="5"
              maxlength="2000"
              placeholder="z. B. Bohren, Massivholz"
              class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
            />
          </label>
        </div>
      </template>
      <template #competencies>
        <CompetencyPicker v-model="form.competency_ids" :catalogs="catalogs" />
      </template>
    </TabPanes>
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
