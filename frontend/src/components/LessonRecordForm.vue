<script setup>
// The record of a lesson block (concept W4 to W6). Starts from the record,
// or from what is planned.
import { computed, onMounted, reactive, ref } from 'vue'

import { useAnnualPlanStore } from '../stores/annualPlan'
import { useTechniquesStore } from '../stores/masterData'
import BusyButton from './BusyButton.vue'

const props = defineProps({
  // A block of the week.
  block: { type: Object, required: true },
  busy: { type: Boolean, default: false },
  error: { type: String, default: null },
})
const emit = defineEmits(['submit', 'cancel', 'remove'])

const annualPlan = useAnnualPlanStore()
const allTechniques = useTechniquesStore()

// Learning units of the group. `null` until loaded.
const units = ref(null)
const loadError = ref(null)

const recorded = props.block.record
const form = reactive({
  learning_unit_id: props.block.learning_unit?.id ?? null,
  remark: recorded?.remark ?? '',
  technique_ids: [...(recorded?.technique_ids ?? [])],
  finished: false,
})

onMounted(async () => {
  const [plan, list] = await Promise.all([
    annualPlan.planOf(props.block.learning_group_id),
    allTechniques.load(),
  ])
  loadError.value = plan.message ?? list.message
  if (!loadError.value) {
    units.value = plan.data.units
  }
})

// The techniques of the learning unit, and those already recorded for it.
const techniques = computed(() => {
  const unit = units.value.find((entry) => entry.id === form.learning_unit_id)
  if (!unit) {
    return []
  }
  const ids = new Set(unit.technique_ids)
  if (unit.id === props.block.learning_unit?.id) {
    recorded?.technique_ids.forEach((id) => ids.add(id))
  }
  return allTechniques.list.filter((technique) => ids.has(technique.id))
})

function unitLabel(unit) {
  const planned = !recorded && unit.id === props.block.learning_unit?.id
  return planned ? `${unit.name} (geplant)` : unit.name
}

function submit() {
  const offered = techniques.value.map((technique) => technique.id)
  emit('submit', {
    learning_unit_id: form.learning_unit_id,
    remark: form.remark || null,
    technique_ids: form.technique_ids.filter((id) => offered.includes(id)),
    finished: form.finished && form.learning_unit_id !== null,
  })
}
</script>

<template>
  <p v-if="loadError" class="text-red-700" role="alert">{{ loadError }}</p>
  <p v-else-if="units === null" class="text-slate-500">Wird geladen …</p>
  <form v-else class="grid grid-cols-1 gap-4" @submit.prevent="submit">
    <label class="block text-sm font-medium text-slate-700">
      Lerneinheit
      <select
        v-model="form.learning_unit_id"
        class="mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-base"
      >
        <option v-for="unit in units" :key="unit.id" :value="unit.id">{{ unitLabel(unit) }}</option>
        <option :value="null">Ohne Lerneinheit</option>
      </select>
    </label>

    <fieldset v-if="techniques.length">
      <legend class="text-sm font-medium text-slate-700">
        Arbeitstechniken <span class="font-normal text-slate-500">(optional)</span>
      </legend>
      <div class="mt-1 flex flex-wrap gap-2">
        <label
          v-for="technique in techniques"
          :key="technique.id"
          class="flex max-w-full cursor-pointer items-center gap-2 rounded-lg border px-3 py-1.5"
          :class="
            form.technique_ids.includes(technique.id)
              ? 'border-teal-700 bg-teal-50 text-teal-900'
              : 'border-slate-300 hover:bg-slate-50'
          "
        >
          <input
            v-model="form.technique_ids"
            type="checkbox"
            :value="technique.id"
            class="size-4 shrink-0 accent-teal-700"
          />
          <span class="min-w-0 wrap-anywhere">{{ technique.name }}</span>
        </label>
      </div>
    </fieldset>

    <label class="block text-sm font-medium text-slate-700">
      Bemerkung <span class="font-normal text-slate-500">(optional)</span>
      <textarea
        v-model.trim="form.remark"
        rows="3"
        maxlength="2000"
        class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
      />
    </label>

    <label v-if="form.learning_unit_id !== null" class="flex items-start gap-2">
      <input v-model="form.finished" type="checkbox" class="mt-1 size-4 shrink-0 accent-teal-700" />
      <span>
        <span class="block text-sm font-medium text-slate-700">Lerneinheit ist fertig</span>
        <span class="block text-sm text-slate-600">
          Setzt ihre Stunden im Jahresplan auf die gehaltenen. Die nächste Lerneinheit rückt vor.
        </span>
      </span>
    </label>

    <p v-if="error" class="text-sm text-red-700" role="alert">{{ error }}</p>
    <div class="flex flex-wrap justify-end gap-2">
      <button
        v-if="recorded"
        type="button"
        class="mr-auto rounded-lg px-4 py-2 font-medium text-red-700 hover:bg-red-50"
        @click="emit('remove')"
      >
        Nachweis entfernen
      </button>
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
