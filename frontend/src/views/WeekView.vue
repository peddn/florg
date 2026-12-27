<script setup>
// All lesson blocks of one week and their records (concept W1, W3). Days stand side by side on
// wide screens and below each other on a phone.
import { computed, nextTick, ref, watch } from 'vue'
import { useRoute } from 'vue-router'

import BlockNotesDialog from '../components/BlockNotesDialog.vue'
import ConfirmDialog from '../components/ConfirmDialog.vue'
import LessonRecordForm from '../components/LessonRecordForm.vue'
import ModalDialog from '../components/ModalDialog.vue'
import WeekBlock from '../components/WeekBlock.vue'
import { countOf, formatDate, formatShortDate, periodRange, today } from '../format'
import { useLearningGroupsStore } from '../stores/learningGroups'
import { useWeekStore } from '../stores/week'
import { groupColor, WEEKDAYS } from '../timetable'

const store = useWeekStore()
const groups = useLearningGroupsStore()
const route = useRoute()

const loadError = ref(null)
const dayElements = ref([])

const week = computed(() => store.week)

// The open window, or null: { type, block } with the types 'record',
// 'remove' and 'notes'.
const dialog = ref(null)
const busy = ref(false)
const error = ref(null)
// Blocks that are being confirmed with a single tap, and what went wrong,
// both by block id.
const holding = ref(new Set())
const holdErrors = ref({})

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
    holdErrors.value = {}
    if (result.ok) {
      await nextTick()
      if (route.hash) {
        showTarget()
      } else if (!date) {
        showToday()
      }
    }
  },
  { immediate: true },
)
// Another block of the week that is already shown.
watch(
  () => route.hash,
  () => nextTick(showTarget),
)

// Shows the block the address points to, e.g. the oldest open one.
function showTarget() {
  if (route.hash) {
    document.getElementById(route.hash.slice(1))?.scrollIntoView({ block: 'center' })
  }
}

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

// Confirms a block exactly as it is shown, with nobody missing.
async function hold(block) {
  holding.value.add(block.id)
  delete holdErrors.value[block.id]
  const result = await store.saveRecord(block.id, {
    learning_unit_id: block.learning_unit?.id ?? null,
    remark: null,
    technique_ids: [],
    finished: false,
    absent_student_ids: [],
  })
  holding.value.delete(block.id)
  if (!result.ok) {
    holdErrors.value[block.id] = result.message
  }
}

function show(type, block) {
  error.value = null
  dialog.value = { type, block }
}

function setOpen(open) {
  if (!open) {
    dialog.value = null
  }
}

// Runs a change and closes the window if it worked.
async function run(request) {
  busy.value = true
  error.value = null
  const result = await request
  busy.value = false
  if (result.ok) {
    dialog.value = null
  } else {
    error.value = result.message
  }
}

function save(input) {
  return run(store.saveRecord(dialog.value.block.id, input))
}

function remove() {
  return run(store.removeRecord(dialog.value.block.id))
}

// "7a Technik, Mo., 21.09.2026, 1.–2. Stunde"
function blockText(block) {
  const day = week.value.days.find((entry) => entry.blocks.some((other) => other.id === block.id))
  return `${block.learning_group_name}, ${formatDate(day.date)}, ${periodRange(block)}`
}

function removeText(block) {
  const text = `${blockText(block)}: Der Nachweis wird mit Fehlenden und Bemerkung gelöscht.`
  return block.record?.note_count
    ? `${text} Notizen bleiben in der Schülerübersicht, aber ohne Bezug zum Block.`
    : text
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

      <RouterLink
        v-if="week.open_records.count > 0"
        :to="{
          ...weekLink(week.open_records.oldest.date),
          hash: `#block-${week.open_records.oldest.id}`,
        }"
        class="mt-3 inline-block rounded-lg bg-amber-100 px-3 py-2 text-sm font-medium text-amber-900 hover:bg-amber-200"
        data-testid="open-records"
      >
        {{ countOf(week.open_records.count, 'offener Nachweis', 'offene Nachweise') }}
        <span class="underline">Zum ältesten</span>
      </RouterLink>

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
            :highlighted="route.hash === `#block-${block.id}`"
            :busy="holding.has(block.id)"
            :error="holdErrors[block.id]"
            @hold="hold(block)"
            @edit="show('record', block)"
            @notes="show('notes', block)"
          />
        </section>
      </div>

      <!-- A stray click must not throw away the remark. -->
      <ModalDialog
        :open="dialog?.type === 'record'"
        title="Nachweis"
        :description="dialog && blockText(dialog.block)"
        keep-open
        @update:open="setOpen"
      >
        <LessonRecordForm
          v-if="dialog?.type === 'record'"
          :block="dialog.block"
          :busy="busy"
          :error="error"
          @submit="save"
          @cancel="setOpen(false)"
          @remove="show('remove', dialog.block)"
        />
      </ModalDialog>

      <BlockNotesDialog
        v-if="dialog?.type === 'notes'"
        :block-id="dialog.block.id"
        :description="blockText(dialog.block)"
        @changed="store.reload()"
        @close="setOpen(false)"
      />

      <ConfirmDialog
        :open="dialog?.type === 'remove'"
        title="Nachweis entfernen?"
        :message="dialog ? removeText(dialog.block) : ''"
        confirm-label="Entfernen"
        :busy="busy"
        :error="error"
        @confirm="remove"
        @update:open="setOpen"
      />
    </template>
  </main>
</template>
