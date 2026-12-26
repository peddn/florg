<script setup>
// Sections of a catalog with their competencies. Shows itself again for
// the sections below.
defineProps({
  // [{ number, title, sections, competencies: [{ text }] }]
  sections: { type: Array, required: true },
  // Heading level of these sections, for screen readers.
  level: { type: Number, default: 2 },
})

const headingClasses = { 2: 'text-xl font-semibold', 3: 'text-lg font-semibold' }
</script>

<template>
  <div class="grid gap-5">
    <section v-for="section in sections" :key="section.number">
      <component
        :is="`h${Math.min(level, 6)}`"
        :class="headingClasses[level] ?? 'font-semibold'"
      >
        <span class="mr-1 text-slate-500">{{ section.number }}</span>
        {{ section.title }}
      </component>
      <ul
        v-if="section.competencies.length"
        class="mt-1.5 max-w-4xl list-disc space-y-1 pl-6 marker:text-slate-400"
      >
        <li v-for="(competency, index) in section.competencies" :key="index">
          {{ competency.text }}
        </li>
      </ul>
      <CatalogTree
        v-if="section.sections.length"
        class="mt-3 border-l-2 border-slate-100 pl-3 sm:pl-4"
        :sections="section.sections"
        :level="level + 1"
      />
    </section>
  </div>
</template>
