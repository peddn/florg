<script setup>
// One lesson block in the week: group, learning unit, its description and
// techniques, and its record (concept W1, W3).
import { computed } from 'vue'

import { countOf, periodRange } from '../format'
import BusyButton from './BusyButton.vue'

const props = defineProps({
  block: { type: Object, required: true },
  yearId: { type: [String, Number], required: true },
  // Classes with the color of the learning group.
  color: { type: String, required: true },
  // Whether the address points to this block.
  highlighted: { type: Boolean, default: false },
  // Whether the record is being saved with a single tap.
  busy: { type: Boolean, default: false },
  error: { type: String, default: null },
})
// `hold` confirms the block as planned, `edit` opens the record, `notes`
// the notes.
const emit = defineEmits(['hold', 'edit', 'notes'])

const techniques = computed(
  () => (props.block.record ?? props.block.learning_unit)?.techniques ?? [],
)
// Only that it is rated: stars must not show on a projector (B7a).
const rated = computed(() => props.block.record?.rated_student_ids.length > 0)
const absentCount = computed(() => props.block.record?.absent_student_ids.length ?? 0)
</script>

<template>
  <article
    :id="`block-${block.id}`"
    class="overflow-hidden rounded-lg border bg-white text-sm shadow-sm"
    :class="[
      block.open ? 'border-amber-500' : 'border-slate-200',
      { 'ring-2 ring-amber-500': highlighted },
    ]"
    data-testid="week-block"
  >
    <header
      class="px-3 py-1.5"
      :class="block.status === 'cancelled' ? 'bg-slate-100 text-slate-600' : color"
    >
      <p class="flex justify-between text-xs">
        {{ periodRange(block) }}
        <span v-if="block.record" class="font-semibold">
          ✓ {{ rated ? 'bewertet' : 'gehalten' }}
        </span>
        <span
          v-else-if="block.open"
          class="rounded-sm bg-amber-100 px-1.5 font-semibold text-amber-900"
        >
          offen
        </span>
      </p>
      <h3 class="font-semibold wrap-anywhere">
        <RouterLink
          :to="{ name: 'learningGroup', params: { yearId, groupId: block.learning_group_id } }"
          class="hover:underline"
          :class="{ 'line-through': block.status === 'cancelled' }"
        >
          {{ block.learning_group_name }}
        </RouterLink>
      </h3>
    </header>
    <div
      v-if="block.status === 'cancelled' || block.learning_unit || block.unplanned || block.record"
      class="px-3 py-2 wrap-anywhere"
    >
      <p v-if="block.status === 'cancelled'" class="text-slate-600">
        Ausfall<template v-if="block.cancel_reason">: {{ block.cancel_reason }}</template>
      </p>
      <template v-else-if="block.learning_unit">
        <p class="font-medium">
          <RouterLink
            :to="{ name: 'annualPlan', params: { yearId, groupId: block.learning_group_id } }"
            class="hover:underline"
          >
            {{ block.learning_unit.name }}
          </RouterLink>
        </p>
        <p v-if="block.learning_unit.description" class="mt-1 whitespace-pre-line text-slate-700">
          {{ block.learning_unit.description }}
        </p>
        <!-- Once the block is held, only the techniques that were used. -->
        <p v-if="techniques.length" class="mt-1 text-slate-600">
          <span class="sr-only">Arbeitstechniken: </span>
          {{ techniques.join(', ') }}
        </p>
      </template>
      <p v-else class="text-slate-500">
        {{ block.record ? 'Ohne Lerneinheit' : 'unverplant' }}
      </p>
      <!-- Only how many: the names must not show on a projector (W6a). -->
      <p v-if="absentCount" class="mt-1 font-medium text-red-800">
        {{ countOf(absentCount, 'fehlt', 'fehlen') }}
      </p>
      <p v-if="block.record?.remark" class="mt-1 whitespace-pre-line italic">
        {{ block.record.remark }}
      </p>
    </div>
    <footer v-if="block.recordable" class="border-t border-slate-100 px-3 py-2">
      <div class="flex flex-wrap gap-x-4 gap-y-2">
        <BusyButton
          v-if="!block.record"
          class="min-h-10 grow rounded-lg bg-teal-700 px-3 py-1.5 font-medium text-white hover:bg-teal-800"
          :busy="busy"
          @click="emit('hold')"
        >
          <span>
            {{ block.learning_unit ? 'Wie geplant gehalten' : 'Gehalten' }}
            <span class="block text-xs font-normal">niemand fehlt</span>
          </span>
        </BusyButton>
        <button
          type="button"
          class="rounded-lg font-medium"
          :class="
            block.record
              ? '-mx-2 px-2 py-1 text-teal-800 hover:bg-teal-50'
              : 'min-h-10 grow border border-slate-300 px-3 py-1.5 hover:bg-slate-100'
          "
          @click="emit('edit')"
        >
          {{ block.record ? 'Nachweis ändern' : 'Anders …' }}
        </button>
        <RouterLink
          v-if="block.record && block.learning_unit"
          :to="{ name: 'rating', params: { yearId, blockId: block.id } }"
          class="-mx-2 rounded-lg px-2 py-1 font-medium text-teal-800 hover:bg-teal-50"
        >
          {{ rated ? 'Bewertung ändern' : 'Bewerten' }}
        </RouterLink>
        <!-- Only how many: the texts must not show on a projector (B8b). -->
        <button
          v-if="block.record"
          type="button"
          class="-mx-2 rounded-lg px-2 py-1 font-medium text-teal-800 hover:bg-teal-50"
          @click="emit('notes')"
        >
          Notizen<template v-if="block.record.note_count"> ({{ block.record.note_count }})</template>
        </button>
      </div>
      <p v-if="error" class="mt-2 text-red-700" role="alert">{{ error }}</p>
    </footer>
  </article>
</template>
