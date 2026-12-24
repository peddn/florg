<script setup>
// The weekly grid of a timetable. With `editable`, every place is a button.
import { computed } from 'vue'

import { groupColor, LAST_PERIOD, placeKey, WEEKDAYS } from '../timetable'

const props = defineProps({
  // Places as returned by `toPlaces`.
  places: { type: Object, required: true },
  // All learning groups of the school year.
  groups: { type: Array, required: true },
  editable: { type: Boolean, default: false },
})
const emit = defineEmits(['choose'])

// Without editing, the grid ends with the last lesson that is used.
const SHORTEST_DAY = 6
const periods = computed(() => {
  const used = Object.keys(props.places).map((key) => Number(key.split('-')[1]))
  return props.editable ? LAST_PERIOD : Math.max(SHORTEST_DAY, ...used)
})

function name(id) {
  return props.groups.find((group) => group.id === id)?.name ?? ''
}

// What a place shows: one lesson for every week, or one each for A and B.
function lessons(weekday, period) {
  const place = props.places[placeKey(weekday, period)]
  if (!place || (place[1] === null && place[2] === null)) {
    return []
  }
  if (place[1] === place[2]) {
    return [{ week: null, id: place[1] }]
  }
  return [
    { week: 'A', id: place[1] },
    { week: 'B', id: place[2] },
  ]
}

function placeLabel(weekday, period) {
  const content = lessons(weekday.value, period)
    .filter((lesson) => lesson.id !== null)
    .map((lesson) => (lesson.week ? `${lesson.week}: ${name(lesson.id)}` : name(lesson.id)))
    .join(', ')
  return `${weekday.label}, ${period}. Stunde: ${content || 'frei'}`
}
</script>

<template>
  <div class="relative overflow-x-auto rounded-xl border border-slate-200 bg-white">
    <table class="w-full min-w-2xl table-fixed border-collapse text-sm">
      <thead>
        <tr class="border-b border-slate-200 text-slate-500">
          <th scope="col" class="sticky left-0 z-10 w-10 bg-white py-2 font-medium">
            <span class="sr-only">Stunde</span>
          </th>
          <th
            v-for="weekday in WEEKDAYS"
            :key="weekday.value"
            scope="col"
            class="px-1 py-2 font-medium"
          >
            {{ weekday.label }}
          </th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="period in periods" :key="period" class="border-b border-slate-100 last:border-0">
          <th
            scope="row"
            class="sticky left-0 z-10 bg-white text-center font-medium text-slate-500 tabular-nums"
          >
            {{ period }}
          </th>
          <td v-for="weekday in WEEKDAYS" :key="weekday.value" class="h-12 p-0.5">
            <component
              :is="editable ? 'button' : 'div'"
              :type="editable ? 'button' : undefined"
              :aria-label="editable ? placeLabel(weekday, period) : undefined"
              class="flex h-full w-full flex-col gap-0.5 rounded-md sm:flex-row"
              :class="{ 'border border-dashed border-slate-300 hover:border-teal-700': editable }"
              @click="editable && emit('choose', weekday.value, period)"
            >
              <span
                v-for="lesson in lessons(weekday.value, period)"
                :key="lesson.week"
                class="flex min-w-0 flex-1 items-center gap-1 rounded-md px-1.5 text-left text-xs leading-tight"
                :class="lesson.id === null ? 'bg-slate-50 text-slate-400' : groupColor(groups, lesson.id)"
                :title="lesson.id === null ? undefined : name(lesson.id)"
              >
                <span v-if="lesson.week" class="font-semibold">{{ lesson.week }}</span>
                <span class="line-clamp-3 min-w-0 wrap-break-word">
                  {{ lesson.id === null ? '–' : name(lesson.id) }}
                </span>
              </span>
            </component>
          </td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
