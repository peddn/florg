<script setup>
// The overview of a student as a document. Looks the same on the screen and
// on paper, like `RecordDocument` (concept P5 to P5c).
import {
  addressLabel,
  countOf,
  formatDate,
  formatShortDate,
  fullName,
  periodRange,
  today,
} from '../format'
import { absencesText, classText, membershipText, starsText } from '../overviewText'

defineProps({
  // The overview as the backend answers it.
  overview: { type: Object, required: true },
  // Whether to show every single observation.
  details: { type: Boolean, required: true },
})

function weekLink(year, entry) {
  return {
    name: 'week',
    params: { yearId: year.id, date: entry.date },
    hash: `#block-${entry.block_id}`,
  }
}

const labelClass = 'mt-4 break-after-avoid font-bold'
</script>

<template>
  <article class="text-[15px] leading-normal [print-color-adjust:exact] print:text-[9.5pt]">
    <header
      class="flex flex-wrap items-end justify-between gap-x-6 gap-y-2 border-l-6 border-teal-700 pl-5"
    >
      <div class="min-w-0">
        <p class="text-[0.9em] font-bold tracking-widest text-teal-700 uppercase">
          Schülerübersicht
        </p>
        <h1 class="text-[2.2em] leading-tight font-bold wrap-anywhere">{{ fullName(overview) }}</h1>
      </div>
      <p class="text-slate-600">
        Anrede: {{ addressLabel(overview.form_of_address) }}<br />Stand
        {{ formatShortDate(today(), true) }}
      </p>
    </header>

    <section v-for="year in overview.years" :key="year.id" data-testid="overview-year">
      <h2
        class="mt-8 flex break-after-avoid flex-wrap justify-between gap-x-4 border-b border-teal-700 pb-1 text-[1.15em] font-bold text-teal-700"
      >
        <span>Schuljahr {{ year.name }}</span>
        <span>{{ classText(year) }}</span>
      </h2>

      <h3 :class="labelClass">Lerngruppen</h3>
      <p v-if="year.memberships.length === 0" class="text-slate-600">Keine Lerngruppe.</p>
      <ul v-else>
        <li
          v-for="(membership, index) in year.memberships"
          :key="index"
          class="flex flex-wrap gap-x-3"
        >
          <span class="min-w-0 wrap-anywhere">{{ membership.learning_group_name }}</span>
          <span class="text-slate-600">{{ membershipText(membership) }}</span>
        </li>
      </ul>

      <h3 :class="labelClass">Fehlzeiten</h3>
      <p class="text-slate-600" data-testid="absences">{{ absencesText(year.absences) }}</p>
      <ul v-if="year.absences.length">
        <li v-for="absence in year.absences" :key="absence.block_id" class="flex flex-wrap gap-x-3">
          <RouterLink
            :to="weekLink(year, absence)"
            class="hover:underline"
            title="In der Wochenansicht zeigen"
          >
            {{ formatDate(absence.date) }}
          </RouterLink>
          <span class="text-slate-600">
            {{ periodRange(absence) }}, {{ absence.learning_group_name }}
          </span>
        </li>
      </ul>

      <h3 :class="labelClass">Sterne</h3>
      <p v-if="year.sections.length === 0" class="text-slate-600">Keine Bewertungen.</p>
      <div
        v-for="section in year.sections"
        :key="`${section.number} ${section.title}`"
        class="border-b border-slate-200 py-2 last:border-0"
        data-testid="overview-section"
      >
        <div class="break-inside-avoid" :class="{ 'break-after-avoid': details }">
          <h4 class="font-medium wrap-anywhere">
            <span class="mr-1 text-slate-500">{{ section.number }}</span> {{ section.title }}
          </h4>
          <p class="text-slate-600">{{ starsText(section) }}</p>
        </div>
        <template v-if="details">
          <div
            v-for="(competency, index) in section.competencies"
            :key="index"
            class="mt-2 break-inside-avoid border-l-2 border-slate-200 pl-3 text-[0.95em]"
            data-testid="overview-details"
          >
            <p class="wrap-anywhere">{{ competency.text }}</p>
            <ul class="mt-1 flex flex-wrap gap-x-5 gap-y-1">
              <li v-for="observation in competency.observations" :key="observation.block_id">
                <RouterLink
                  :to="weekLink(year, observation)"
                  class="text-slate-600 hover:underline"
                  title="In der Wochenansicht zeigen"
                >
                  {{ formatShortDate(observation.date, true) }}
                </RouterLink>
                <span
                  class="ml-1.5 whitespace-nowrap"
                  :class="observation.stars === 3 ? 'text-slate-600' : 'font-bold'"
                >
                  {{ countOf(observation.stars, 'Stern', 'Sterne') }}
                </span>
              </li>
            </ul>
          </div>
        </template>
      </div>
    </section>
  </article>
</template>
