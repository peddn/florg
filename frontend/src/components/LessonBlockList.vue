<script setup>
// The lesson blocks of a learning group, one card per month. Choosing a
// block emits it.
import { computed } from 'vue'

import { formatDayMonth, formatMonth, hintLabel, periodRange } from '../format'

const props = defineProps({
  blocks: { type: Array, required: true },
})
const emit = defineEmits(['choose'])

// Blocks are only marked as unplanned if there is a plan at all (D-J4). Then
// at least one block has a learning unit.
const hasPlan = computed(() => props.blocks.some((block) => block.learning_unit))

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
        <li v-for="block in month.blocks" :key="block.id">
          <button
            type="button"
            class="grid w-full grid-cols-[6rem_1fr_auto] gap-x-2 px-4 py-1.5 text-left hover:bg-slate-50"
            @click="emit('choose', block)"
          >
            <span
              class="tabular-nums"
              :class="{ 'text-slate-500 line-through': block.status === 'cancelled' }"
            >
              {{ formatDayMonth(block.date) }}
            </span>
            <span
              class="text-slate-600"
              :class="{ 'line-through': block.status === 'cancelled' }"
            >
              {{ periodRange(block) }}
            </span>
            <span class="font-medium text-slate-500">
              {{ block.cycle_week ? (block.cycle_week === 1 ? 'A' : 'B') : '' }}
            </span>
            <span
              v-if="block.status === 'cancelled'"
              class="col-span-2 col-start-2 wrap-anywhere text-slate-600"
            >
              Ausfall<template v-if="block.cancel_reason">: {{ block.cancel_reason }}</template>
            </span>
            <span
              v-else-if="block.learning_unit"
              class="col-span-2 col-start-2 wrap-anywhere"
            >
              {{ block.learning_unit.name }}
            </span>
            <span v-else-if="block.held" class="col-span-2 col-start-2 text-slate-500">
              ohne Lerneinheit
            </span>
            <span v-else-if="hasPlan" class="col-span-2 col-start-2 text-slate-500">
              unverplant
            </span>
            <span v-if="block.held" class="col-span-2 col-start-2 text-teal-800">✓ gehalten</span>
            <span
              v-if="block.status !== 'cancelled' && block.origin === 'manual'"
              class="col-span-2 col-start-2 text-slate-600"
            >
              von Hand angelegt
            </span>
            <span
              v-for="hint in block.hints"
              :key="hint"
              class="col-span-2 col-start-2 font-medium text-amber-800"
            >
              Hinweis: {{ hintLabel(hint) }}
            </span>
          </button>
        </li>
      </ul>
    </section>
  </div>
</template>
