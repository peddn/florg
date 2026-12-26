<script setup>
// One lesson block in the week: group, learning unit, its description and
// techniques (concept W1).
import { periodRange } from '../format'

defineProps({
  block: { type: Object, required: true },
  yearId: { type: [String, Number], required: true },
  // Classes with the color of the learning group.
  color: { type: String, required: true },
})
</script>

<template>
  <article
    class="overflow-hidden rounded-lg border border-slate-200 bg-white text-sm shadow-sm"
    data-testid="week-block"
  >
    <header
      class="px-3 py-1.5"
      :class="block.status === 'cancelled' ? 'bg-slate-100 text-slate-600' : color"
    >
      <p class="text-xs">{{ periodRange(block) }}</p>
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
      v-if="block.status === 'cancelled' || block.learning_unit || block.unplanned"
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
        <p v-if="block.learning_unit.techniques.length" class="mt-1 text-slate-600">
          <span class="sr-only">Arbeitstechniken: </span>
          {{ block.learning_unit.techniques.join(', ') }}
        </p>
      </template>
      <p v-else class="text-slate-500">unverplant</p>
    </div>
  </article>
</template>
