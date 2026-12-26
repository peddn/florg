<script setup>
// One to five stars to tap. Behaviour (arrow keys, screen readers) comes
// from Reka UI. Pages use this component instead of Reka UI directly.
import { RatingItem, RatingItemIndicator, RatingRoot } from 'reka-ui'

import { countOf } from '../format'

defineProps({
  // Names what is rated for screen readers.
  label: { type: String, required: true },
})

const stars = defineModel({ type: Number, required: true })
</script>

<template>
  <RatingRoot v-slot="{ items }" v-model="stars" class="flex" :aria-label="label">
    <RatingItem v-for="item in items" :key="item" v-slot="{ steps }" :item="item" as="span">
      <!-- The usual 3 stars stay pale, so that exceptions stand out. -->
      <RatingItemIndicator
        v-for="step in steps"
        :key="step"
        :step="step"
        :aria-label="countOf(step, 'Stern', 'Sterne')"
        class="flex h-11 w-10 items-center justify-center rounded-lg text-slate-300 hover:bg-slate-100 focus-visible:outline-2 focus-visible:outline-teal-700"
        :class="stars === 3 ? 'data-[state=active]:text-slate-500' : 'data-[state=active]:text-amber-500'"
      >
        <svg viewBox="0 0 24 24" class="size-7" fill="currentColor" aria-hidden="true">
          <path
            d="M12 2.5l2.9 6 6.6.9-4.8 4.6 1.2 6.5-5.9-3.2-5.9 3.2 1.2-6.5L2.5 9.4l6.6-.9z"
          />
        </svg>
      </RatingItemIndicator>
    </RatingItem>
  </RatingRoot>
</template>
