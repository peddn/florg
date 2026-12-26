<script setup>
// The record of a lesson block (concept W4 to W6a). Starts from the record,
// or from what is planned.
import { computed, onMounted, reactive, ref } from 'vue'

import { fullName } from '../format'
import { useAnnualPlanStore } from '../stores/annualPlan'
import { useTechniquesStore } from '../stores/masterData'
import { useWeekStore } from '../stores/week'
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
const week = useWeekStore()

const recorded = props.block.record

// Students with stars in this block. While there are any, the learning
// unit is fixed and the record stays (concept W8).
const ratedIds = recorded?.rated_student_ids ?? []

// Learning units of the group. `null` until loaded.
const units = ref(null)
// Students who belong to the group on this day.
const members = ref([])
const loadError = ref(null)

const form = reactive({
  learning_unit_id: props.block.learning_unit?.id ?? null,
  remark: recorded?.remark ?? '',
  technique_ids: [...(recorded?.technique_ids ?? [])],
  finished: false,
  absent_student_ids: [...(recorded?.absent_student_ids ?? [])],
})

onMounted(async () => {
  const [plan, list, students] = await Promise.all([
    annualPlan.planOf(props.block.learning_group_id),
    allTechniques.load(),
    week.membersOf(props.block.id),
  ])
  loadError.value = plan.message ?? list.message ?? students.message
  if (!loadError.value) {
    units.value = plan.data.units
    members.value = students.data
  }
})

// The class only matters in a group of several classes.
const severalClasses = computed(
  () => new Set(members.value.map((student) => student.school_class_name)).size > 1,
)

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

// Those who lose their stars because they were missing after all (B2).
const losing = computed(() =>
  members.value.filter(
    ({ id }) => ratedIds.includes(id) && form.absent_student_ids.includes(id),
  ),
)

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
    absent_student_ids: form.absent_student_ids,
  })
}
</script>

<template>
  <p v-if="loadError" class="text-red-700" role="alert">{{ loadError }}</p>
  <p v-else-if="units === null" class="text-slate-500">Wird geladen …</p>
  <form v-else class="grid grid-cols-1 gap-4" @submit.prevent="submit">
    <fieldset>
      <legend class="text-sm font-medium text-slate-700">
        Wer fehlt?
        <span class="font-normal text-slate-500" data-testid="absent-count">
          ({{ form.absent_student_ids.length || 'niemand' }})
        </span>
      </legend>
      <p v-if="members.length === 0" class="mt-1 text-sm text-slate-500">
        An diesem Tag gehört niemand zur Lerngruppe.
      </p>
      <div v-else class="mt-1 grid grid-cols-2 gap-2 sm:grid-cols-3" data-testid="members">
        <label
          v-for="student in members"
          :key="student.id"
          class="flex min-h-11 cursor-pointer items-center gap-2 rounded-lg border px-2 py-1 text-sm"
          :class="
            form.absent_student_ids.includes(student.id)
              ? 'border-red-700 bg-red-50 font-medium text-red-900'
              : 'border-slate-300 hover:bg-slate-50'
          "
        >
          <input
            v-model="form.absent_student_ids"
            type="checkbox"
            :value="student.id"
            class="size-4 shrink-0 accent-red-700"
          />
          <span class="min-w-0 wrap-anywhere">
            {{ fullName(student) }}
            <span v-if="severalClasses" class="font-normal text-slate-500">
              {{ student.school_class_name }}
            </span>
          </span>
        </label>
      </div>
      <p v-if="losing.length" class="mt-2 text-sm text-amber-900" data-testid="losing-stars">
        Beim Speichern entfallen die Sterne in diesem Block für
        {{ losing.map(fullName).join(', ') }}.
      </p>
    </fieldset>

    <label class="block text-sm font-medium text-slate-700">
      Lerneinheit
      <select
        v-model="form.learning_unit_id"
        :disabled="ratedIds.length > 0"
        class="mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-base disabled:bg-slate-100 disabled:text-slate-600"
      >
        <option v-for="unit in units" :key="unit.id" :value="unit.id">{{ unitLabel(unit) }}</option>
        <option :value="null">Ohne Lerneinheit</option>
      </select>
      <span v-if="ratedIds.length" class="mt-1 block font-normal text-slate-600">
        Der Block ist bewertet. Um die Lerneinheit zu ändern oder den Nachweis zu entfernen,
        entferne zuerst die Bewertung.
      </span>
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

    <!-- Always in reach, so that tapping who is missing needs no scrolling. -->
    <div class="sticky -bottom-5 -mx-5 -mb-5 border-t border-slate-200 bg-white px-5 py-3">
      <p v-if="error" class="mb-2 text-sm text-red-700" role="alert">{{ error }}</p>
      <div class="flex flex-wrap justify-end gap-2">
        <button
          v-if="recorded && ratedIds.length === 0"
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
    </div>
  </form>
</template>
