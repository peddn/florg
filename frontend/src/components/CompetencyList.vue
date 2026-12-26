<script setup>
// Shows chosen competencies below the headings of their sections.
import { computed } from 'vue'

import { filterSections, sectionsWithCompetencies } from '../competencies'

const props = defineProps({
  // All catalogs with their trees.
  catalogs: { type: Array, required: true },
  // Ids of the competencies to show.
  ids: { type: Array, required: true },
})

const sections = computed(() =>
  filterSections(sectionsWithCompetencies(props.catalogs), ({ id }) => props.ids.includes(id)),
)
</script>

<template>
  <div class="grid gap-3">
    <section v-for="section in sections" :key="section.key">
      <h3 class="font-medium">
        <span class="mr-1 text-slate-500">{{ section.number }}</span>
        {{ section.title }}
      </h3>
      <p v-if="catalogs.length > 1" class="text-xs text-slate-500">{{ section.catalogTitle }}</p>
      <ul class="mt-1 list-disc space-y-1 pl-6 text-sm marker:text-slate-400">
        <li v-for="competency in section.competencies" :key="competency.id">
          {{ competency.text }}
        </li>
      </ul>
    </section>
  </div>
</template>
