<script setup>
// All lesson blocks of one week (concept W1). Days stand side by side on
// wide screens and below each other on a phone.
import { computed, nextTick, ref, watch } from 'vue'
import { useRoute } from 'vue-router'

import WeekBlock from '../components/WeekBlock.vue'
import { formatShortDate, today } from '../format'
import { useLearningGroupsStore } from '../stores/learningGroups'
import { useWeekStore } from '../stores/week'
import { groupColor, WEEKDAYS } from '../timetable'

const store = useWeekStore()
const groups = useLearningGroupsStore()
const route = useRoute()

const loadError = ref(null)
const dayElements = ref([])

const week = computed(() => store.week)

watch(
  () => route.params.yearId,
  (yearId) => {
    if (yearId) {
      // Only the colors depend on this list.
      groups.load(Number(yearId))
    }
  },
  { immediate: true },
)

watch(
  [() => route.params.yearId, () => route.params.date],
  async ([yearId, date]) => {
    if (route.name !== 'week') {
      return
    }
    const result = await store.load(Number(yearId), date)
    if (!result.current) {
      return
    }
    loadError.value = result.message
    if (result.ok && !date) {
      await nextTick()
      showToday()
    }
  },
  { immediate: true },
)

// With the days below each other, today may be far down.
function showToday() {
  const index = store.week.days.findIndex((day) => day.date === today())
  const stacked = !window.matchMedia('(min-width: 64rem)').matches
  if (index > 0 && stacked) {
    dayElements.value[index]?.scrollIntoView({ block: 'start' })
  }
}

// Neutral until the learning groups are loaded.
function colorOf(block) {
  return groups.list
    ? groupColor(groups.list, block.learning_group_id)
    : 'bg-slate-200 text-slate-950'
}

function weekLink(date) {
  return { name: 'week', params: { yearId: route.params.yearId, date } }
}

function emptyText(day) {
  if (!day.in_school_year) {
    return 'Außerhalb des Schuljahres'
  }
  return day.free_periods.length ? null : 'Kein Unterricht'
}

const steps = computed(() => [
  { label: 'Vorige Woche', symbol: '‹', date: week.value.previous },
  { label: 'Nächste Woche', symbol: '›', date: week.value.next },
])
const stepClass =
  'flex size-10 items-center justify-center rounded-lg border border-slate-300 bg-white text-xl'
</script>

<template>
  <main class="mx-auto max-w-screen-2xl p-4">
    <p v-if="loadError" class="mb-4 text-red-700" role="alert">{{ loadError }}</p>
    <p v-if="!week && !loadError" class="text-slate-500">Wird geladen …</p>

    <template v-if="week">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <h1 class="text-2xl font-semibold">
          Woche {{ formatShortDate(week.days[0].date) }} bis
          {{ formatShortDate(week.days[4].date, true) }}
          <span
            v-if="week.cycle_week"
            class="ml-1 rounded-lg bg-slate-200 px-2 py-0.5 align-middle text-sm font-medium whitespace-nowrap"
          >
            {{ week.cycle_week === 1 ? 'A-Woche' : 'B-Woche' }}
          </span>
        </h1>
        <nav class="flex gap-2" aria-label="Woche wählen">
          <RouterLink
            :to="weekLink()"
            class="flex h-10 items-center rounded-lg border border-slate-300 bg-white px-4 font-medium hover:bg-slate-100"
          >
            Aktuelle Woche
          </RouterLink>
          <template v-for="step in steps" :key="step.label">
            <RouterLink
              v-if="step.date"
              :to="weekLink(step.date)"
              :class="[stepClass, 'hover:bg-slate-100']"
              :aria-label="step.label"
              :title="step.label"
            >
              {{ step.symbol }}
            </RouterLink>
            <span v-else :class="[stepClass, 'opacity-40']" aria-hidden="true">
              {{ step.symbol }}
            </span>
          </template>
        </nav>
      </div>

      <div class="mt-4 grid grid-cols-1 items-start gap-3 lg:grid-cols-5">
        <section
          v-for="(day, index) in week.days"
          :key="day.date"
          ref="dayElements"
          class="min-w-0 scroll-mt-2 rounded-xl p-2"
          :class="day.date === today() ? 'bg-teal-50 ring-2 ring-teal-700' : 'bg-slate-100'"
          data-testid="week-day"
        >
          <h2 class="flex items-baseline justify-between px-1 font-medium">
            <span>{{ WEEKDAYS[index].label }}</span>
            <span class="text-sm text-slate-600 tabular-nums">
              <span v-if="day.date === today()" class="mr-1 font-semibold text-teal-800">
                Heute
              </span>
              {{ formatShortDate(day.date) }}
            </span>
          </h2>
          <p
            v-for="name in day.free_periods"
            :key="name"
            class="mt-2 rounded-lg bg-amber-50 px-3 py-2 text-sm font-medium text-amber-900"
          >
            {{ name }}
          </p>
          <p
            v-if="day.blocks.length === 0 && emptyText(day)"
            class="mt-2 px-1 text-sm text-slate-500"
          >
            {{ emptyText(day) }}
          </p>
          <WeekBlock
            v-for="block in day.blocks"
            :key="block.id"
            class="mt-2"
            :block="block"
            :year-id="route.params.yearId"
            :color="colorOf(block)"
          />
        </section>
      </div>
    </template>
  </main>
</template>
