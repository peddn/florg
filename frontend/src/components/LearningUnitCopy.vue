<script setup>
// Chooses learning units of another learning group to copy them into the
// open annual plan (concept, J7).
import { computed, ref, watch } from 'vue'

import { useAnnualPlanStore } from '../stores/annualPlan'
import { useLearningGroupsStore } from '../stores/learningGroups'
import { useSchoolYearsStore } from '../stores/schoolYears'
import BusyButton from './BusyButton.vue'
import LearningUnitChoice from './LearningUnitChoice.vue'

const props = defineProps({
  // School year of the open learning group, chosen first.
  yearId: { type: Number, required: true },
  busy: { type: Boolean, default: false },
  error: { type: String, default: null },
})
// Reports the ids of the chosen learning units.
const emit = defineEmits(['submit', 'cancel'])

const plans = useAnnualPlanStore()
const learningGroups = useLearningGroupsStore()
const schoolYears = useSchoolYearsStore()

const sourceYearId = ref(props.yearId)
const sourceGroupId = ref(null)
// Other groups with learning units, and the units of the chosen group.
// `null` until loaded.
const groups = ref(null)
const units = ref(null)
const chosen = ref([])
const loadError = ref(null)

const sourceYearName = computed(
  () => schoolYears.list?.find((year) => year.id === sourceYearId.value)?.name,
)

watch(
  sourceYearId,
  async (id) => {
    groups.value = null
    sourceGroupId.value = null
    loadError.value = null
    const result = await learningGroups.listOf(id)
    // Ignore an answer that arrives after another choice.
    if (id !== sourceYearId.value) {
      return
    }
    if (!result.ok) {
      loadError.value = result.message
      return
    }
    groups.value = result.data.filter(
      (group) => group.id !== plans.groupId && group.planned_lessons > 0,
    )
    if (groups.value.length === 1) {
      sourceGroupId.value = groups.value[0].id
    }
  },
  { immediate: true },
)

watch(sourceGroupId, async (id) => {
  units.value = null
  chosen.value = []
  loadError.value = null
  if (id === null) {
    return
  }
  const result = await plans.planOf(id)
  if (id !== sourceGroupId.value) {
    return
  }
  if (!result.ok) {
    loadError.value = result.message
    return
  }
  units.value = result.data.units
  chosen.value = units.value
    .filter((unit) => !plans.presentNames.has(unit.name.toLowerCase()))
    .map((unit) => unit.id)
})
</script>

<template>
  <form class="grid gap-3" @submit.prevent="emit('submit', chosen)">
    <div class="flex flex-wrap gap-3">
      <label class="block text-sm font-medium text-slate-700">
        Aus dem Schuljahr
        <select
          v-model="sourceYearId"
          :disabled="busy"
          class="mt-1 block rounded-lg border border-slate-300 bg-white px-3 py-2 text-base"
        >
          <option v-for="year in schoolYears.list ?? []" :key="year.id" :value="year.id">
            {{ year.name }}
          </option>
        </select>
      </label>
      <label v-if="groups?.length" class="block text-sm font-medium text-slate-700">
        Lerngruppe
        <select
          v-model="sourceGroupId"
          :disabled="busy"
          class="mt-1 block rounded-lg border border-slate-300 bg-white px-3 py-2 text-base"
        >
          <option :value="null" disabled>Bitte wählen</option>
          <option v-for="group in groups" :key="group.id" :value="group.id">
            {{ group.name }}
          </option>
        </select>
      </label>
    </div>

    <p v-if="loadError" class="text-red-700" role="alert">{{ loadError }}</p>
    <p v-else-if="groups?.length === 0" class="text-slate-700">
      Im Schuljahr {{ sourceYearName }} hat keine andere Lerngruppe Lerneinheiten.
    </p>
    <p
      v-else-if="groups === null || (sourceGroupId !== null && units === null)"
      class="text-slate-500"
    >
      Wird geladen …
    </p>
    <LearningUnitChoice
      v-else-if="units"
      v-model="chosen"
      :units="units"
      :present-names="plans.presentNames"
      :busy="busy"
    />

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
        Übernehmen
      </BusyButton>
    </div>
  </form>
</template>
