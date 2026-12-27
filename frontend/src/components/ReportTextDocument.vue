<script setup>
// The saved report texts of a learning group as a document. Looks the same
// on the screen and on paper, like `RecordDocument` (concept S13).
import { computed } from 'vue'

import { formatShortDate, today } from '../format'
import { studentTitle } from '../reportListText'

const props = defineProps({
  // The list as the backend answers it.
  list: { type: Object, required: true },
})

const written = computed(() => props.list.students.filter((student) => student.text))
</script>

<template>
  <article class="text-[15px] leading-normal [print-color-adjust:exact] print:text-[10pt]">
    <header
      class="flex flex-wrap items-end justify-between gap-x-6 gap-y-2 border-l-6 border-teal-700 pl-5"
    >
      <div class="min-w-0">
        <p class="text-[0.9em] font-bold tracking-widest text-teal-700 uppercase">Zeugnistexte</p>
        <h1 class="text-[2.2em] leading-tight font-bold wrap-anywhere">
          {{ list.learning_group_name }}
        </h1>
        <p class="wrap-anywhere">{{ list.subject_name }}, {{ list.report_type_name }}</p>
      </div>
      <p class="text-slate-600">
        Schuljahr {{ list.school_year_name }}<br />Stand {{ formatShortDate(today(), true) }}
      </p>
    </header>

    <div class="mt-6">
      <section
        v-for="student in written"
        :key="student.id"
        class="break-inside-avoid border-b border-slate-200 py-3 last:border-0"
        data-testid="report-text"
      >
        <h2 class="font-bold wrap-anywhere">{{ studentTitle(student, list.students) }}</h2>
        <p class="mt-0.5 whitespace-pre-line wrap-anywhere">{{ student.text }}</p>
      </section>
    </div>
  </article>
</template>
