<script setup>
// Chooses learning units of the open annual plan and saves them as a file
// (concept, J7).
import { ref } from 'vue'

import { downloadJson, fileNamePart } from '../download'
import { useAnnualPlanStore } from '../stores/annualPlan'
import BusyButton from './BusyButton.vue'
import LearningUnitChoice from './LearningUnitChoice.vue'

const emit = defineEmits(['exported', 'cancel'])

const store = useAnnualPlanStore()

const chosen = ref(store.plan.units.map((unit) => unit.id))
const busy = ref(false)
const error = ref(null)

async function save() {
  busy.value = true
  error.value = null
  const result = await store.exportUnits(chosen.value)
  busy.value = false
  if (!result.ok) {
    error.value = result.message
    return
  }
  const units = result.data.learning_units
  const name = units.length === 1 ? `lerneinheit-${fileNamePart(units[0].name)}` : 'lerneinheiten'
  downloadJson(`${name}.json`, result.data)
  emit('exported')
}
</script>

<template>
  <form class="grid gap-3" @submit.prevent="save">
    <LearningUnitChoice v-model="chosen" :units="store.plan.units" :busy="busy" />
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
        :disabled="chosen.length === 0"
      >
        Datei speichern
      </BusyButton>
    </div>
  </form>
</template>
