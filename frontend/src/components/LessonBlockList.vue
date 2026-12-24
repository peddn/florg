<script setup>
// The lesson blocks of a learning group, one card per month.
import { computed } from 'vue'

import { formatDayMonth, formatMonth, periodRange } from '../format'

const props = defineProps({
  blocks: { type: Array, required: true },
})

const months = computed(() => {
  const months = []
  for (const block of props.blocks) {
    const key = block.date.slice(0, 7)
    if (months[months.length - 1]?.key !== key) {
      months.push({ key, blocks: [], lessons: 0 })
    }
    const month = months[months.length - 1]
    month.blocks.push(block)
    if (block.status !== 'cancelled') {
      month.lessons += block.duration
    }
  }
  return months
})
</script>

<template>
  <div class="grid items-start gap-3 sm:grid-cols-2 lg:grid-cols-3">
    <section
      v-for="month in months"
      :key="month.key"
      class="rounded-xl border border-slate-200 bg-white shadow-sm"
    >
      <h3
        class="flex justify-between border-b border-slate-200 px-4 py-2 font-medium"
      >
        <span>{{ formatMonth(month.key) }}</span>
        <span class="text-slate-500 tabular-nums">{{ month.lessons }} Std.</span>
      </h3>
      <ul class="divide-y divide-slate-100 text-sm">
        <li
          v-for="block in month.blocks"
          :key="block.id"
          class="grid grid-cols-[6rem_1fr_auto] gap-2 px-4 py-1.5"
        >
          <span class="tabular-nums">{{ formatDayMonth(block.date) }}</span>
          <span class="text-slate-600">{{ periodRange(block) }}</span>
          <span v-if="block.cycle_week" class="font-medium text-slate-500">
            {{ block.cycle_week === 1 ? 'A' : 'B' }}
          </span>
        </li>
      </ul>
    </section>
  </div>
</template>
