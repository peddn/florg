<script setup>
// A list of learning units to choose from, with the sum of their lessons.
import { computed } from 'vue'

import { countOf, unitKindLabel } from '../format'

const props = defineProps({
  // [{ id, name, topic_area_name, kind, lesson_quota }], each with
  // `competency_ids` or `competency_count`.
  units: { type: Array, required: true },
  // Names of the target plan in lower case, to point out what it already has.
  presentNames: { type: Set, default: () => new Set() },
  busy: { type: Boolean, default: false },
})
// Ids of the chosen units.
const chosen = defineModel({ type: Array, required: true })

const chosenLessons = computed(() =>
  props.units
    .filter((unit) => chosen.value.includes(unit.id))
    .reduce((sum, unit) => sum + unit.lesson_quota, 0),
)

function competencyCount(unit) {
  return unit.competency_count ?? unit.competency_ids.length
}
</script>

<template>
  <div>
    <ul
      class="max-h-[45dvh] divide-y divide-slate-200 overflow-auto rounded-lg border border-slate-200"
    >
      <li v-for="unit in units" :key="unit.id">
        <label class="flex cursor-pointer items-start gap-3 px-3 py-2 hover:bg-slate-50">
          <input
            v-model="chosen"
            type="checkbox"
            :value="unit.id"
            :disabled="busy"
            class="mt-1 size-4 shrink-0 accent-teal-700"
          />
          <span class="min-w-0 grow">
            <span class="font-medium wrap-anywhere">{{ unit.name }}</span>
            <span class="block text-sm text-slate-600">
              {{ unit.topic_area_name }} · {{ unitKindLabel(unit.kind) }} ·
              {{ countOf(competencyCount(unit), 'Kompetenz', 'Kompetenzen') }}
            </span>
            <span
              v-if="presentNames.has(unit.name.toLowerCase())"
              class="block text-sm font-medium text-amber-800"
            >
              schon vorhanden
            </span>
            <slot name="note" :unit="unit" />
          </span>
          <span class="text-sm whitespace-nowrap tabular-nums">
            {{ countOf(unit.lesson_quota, 'Stunde', 'Stunden') }}
          </span>
        </label>
      </li>
    </ul>
    <p class="mt-2 text-sm text-slate-600" data-testid="chosen-units">
      {{ chosen.length }} ausgewählt, {{ countOf(chosenLessons, 'Stunde', 'Stunden') }}
    </p>
  </div>
</template>
