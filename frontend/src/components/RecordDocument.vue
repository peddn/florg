<script setup>
// The record list as a document. Looks the same on the screen and on paper
// (concept W7a). Sizes follow the font size, which is smaller in print.
import { computed } from 'vue'

import { countOf, formatDayMonth, formatMonth, fullName, periodRange } from '../format'
import { missingText, periodText } from '../recordText'

const props = defineProps({
  // The list as the backend answers it.
  list: { type: Object, required: true },
  yearId: { type: [String, Number], required: true },
})

const totals = computed(() => [
  { count: props.list.held_lessons, label: 'gehalten' },
  { count: props.list.cancelled_lessons, label: 'ausgefallen' },
  { count: props.list.open_lessons, label: 'ohne Nachweis' },
])

// The blocks by month, in order.
const months = computed(() => {
  const groups = new Map()
  for (const block of props.list.blocks) {
    const month = block.date.slice(0, 7)
    groups.set(month, [...(groups.get(month) ?? []), block])
  }
  return [...groups].map(([month, blocks]) => ({ month, blocks }))
})

const headingClass =
  'mt-6 break-after-avoid border-b border-teal-700 pb-1 text-[1.15em] font-bold text-teal-700'
</script>

<template>
  <article class="text-[15px] leading-normal [print-color-adjust:exact] print:text-[9.5pt]">
    <header
      class="flex flex-wrap items-end justify-between gap-x-6 gap-y-2 border-l-6 border-teal-700 pl-5"
    >
      <div class="min-w-0">
        <p class="text-[0.9em] font-bold tracking-widest text-teal-700 uppercase">
          Unterrichtsnachweis
        </p>
        <h1 class="text-[2.2em] leading-tight font-bold wrap-anywhere">
          {{ list.learning_group_name }}
        </h1>
      </div>
      <p class="text-slate-600">
        Schuljahr {{ list.school_year_name }}<br />{{ periodText(list) }}
      </p>
    </header>

    <dl class="mt-6 grid grid-cols-3 gap-3" data-testid="record-totals">
      <div
        v-for="total in totals"
        :key="total.label"
        class="flex flex-col-reverse justify-end rounded-md bg-slate-100 px-3 py-2"
      >
        <dt class="text-[0.9em] text-slate-600">
          {{ total.count === 1 ? 'Stunde' : 'Stunden' }} {{ total.label }}
        </dt>
        <dd class="text-[1.6em] leading-tight font-bold">{{ total.count }}</dd>
      </div>
    </dl>

    <p v-if="list.blocks.length === 0" class="mt-6 text-slate-600">
      In diesem Zeitraum gab es keinen Unterricht.
    </p>
    <section v-for="{ month, blocks } in months" :key="month">
      <h2 :class="headingClass">{{ formatMonth(month) }}</h2>
      <div
        v-for="block in blocks"
        :key="block.id"
        class="grid break-inside-avoid grid-cols-[6.5em_1fr] gap-x-4 border-b border-slate-200 py-2 sm:grid-cols-[6.5em_1fr_13em] print:grid-cols-[6.5em_1fr_13em]"
        data-testid="record-row"
      >
        <div>
          <RouterLink
            :to="{
              name: 'week',
              params: { yearId, date: block.date },
              hash: `#block-${block.id}`,
            }"
            class="font-bold hover:underline"
            title="In der Wochenansicht zeigen"
          >
            {{ formatDayMonth(block.date) }}
          </RouterLink>
          <p class="text-[0.9em] text-slate-500">{{ periodRange(block) }}</p>
        </div>
        <template v-if="block.record">
          <div class="min-w-0 wrap-anywhere">
            <p class="font-bold">{{ block.record.learning_unit_name ?? 'Ohne Lerneinheit' }}</p>
            <p v-if="block.record.techniques.length" class="text-[0.95em] text-slate-600">
              {{ block.record.techniques.join(', ') }}
            </p>
            <p v-if="block.record.remark" class="whitespace-pre-line italic">
              {{ block.record.remark }}
            </p>
          </div>
          <div
            v-if="block.record.absent_students.length"
            class="col-start-2 text-[0.9em] wrap-anywhere sm:col-start-3 print:col-start-3"
          >
            <p class="font-bold text-red-700">
              {{ countOf(block.record.absent_students.length, 'fehlt', 'fehlen') }}
            </p>
            <p>{{ block.record.absent_students.map(fullName).join(', ') }}</p>
          </div>
        </template>
        <p v-else :class="block.status === 'cancelled' ? 'text-slate-500' : 'text-amber-800'">
          {{ missingText(block) }}
        </p>
      </div>
    </section>

    <section v-if="list.units.length" data-testid="record-units">
      <h2 :class="headingClass">Lerneinheiten und Kompetenzen</h2>
      <div v-for="unit in list.units" :key="unit.id" class="border-b border-slate-200 py-3">
        <h3 class="flex break-after-avoid justify-between gap-4">
          <span class="min-w-0 font-bold wrap-anywhere">{{ unit.name }}</span>
          <span class="shrink-0">{{ countOf(unit.lessons, 'Stunde', 'Stunden') }}</span>
        </h3>
        <ul class="text-[0.95em]">
          <li
            v-for="(competency, index) in unit.competencies"
            :key="index"
            class="mt-0.5 grid break-inside-avoid grid-cols-[3.2em_1fr]"
          >
            <span class="text-slate-500">{{ competency.number }}</span>
            <span class="min-w-0 wrap-anywhere">{{ competency.text }}</span>
          </li>
        </ul>
        <p v-if="unit.competencies.length === 0" class="text-slate-500">
          Keine Kompetenzen zugeordnet.
        </p>
      </div>
    </section>

    <footer
      class="mt-16 grid break-inside-avoid grid-cols-2 gap-10 text-[0.85em] text-slate-500"
    >
      <p class="border-t border-slate-500 pt-1">Datum</p>
      <p class="border-t border-slate-500 pt-1">Unterschrift</p>
    </footer>
  </article>
</template>
