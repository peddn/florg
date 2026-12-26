<script setup>
// Chooses competencies from all catalogs, with a keyword search (concept,
// K5). Meant to be a part of a form.
import { computed, ref } from 'vue'

import { filterSections, matchesSearch, sectionsWithCompetencies } from '../competencies'

const props = defineProps({
  // All catalogs with their trees.
  catalogs: { type: Array, required: true },
})

// Ids of the chosen competencies.
const chosen = defineModel({ type: Array, required: true })

const search = ref('')
const onlyChosen = ref(false)

const chosenIds = computed(() => new Set(chosen.value))
const sections = computed(() => sectionsWithCompetencies(props.catalogs))
const visible = computed(() =>
  filterSections(
    sections.value,
    (competency, section) =>
      (!onlyChosen.value || chosenIds.value.has(competency.id)) &&
      matchesSearch(competency, section, search.value),
  ),
)

function toggle(id) {
  chosen.value = chosenIds.value.has(id)
    ? chosen.value.filter((other) => other !== id)
    : [...chosen.value, id]
}
</script>

<template>
  <fieldset class="min-w-0">
    <legend class="text-sm font-medium text-slate-700">
      Kompetenzen
      <span class="font-normal text-slate-500" data-testid="chosen-competencies">
        ({{ chosen.length }} ausgewählt)
      </span>
    </legend>
    <p v-if="sections.length === 0" class="mt-1 text-sm text-slate-600">
      Es gibt noch keine Kompetenzen. Importiere zuerst einen
      <RouterLink :to="{ name: 'catalogs' }" class="text-teal-800 underline">Katalog</RouterLink>.
    </p>
    <template v-else>
      <div class="mt-1 flex flex-wrap items-center gap-x-4 gap-y-2">
        <!-- Enter must not send the form around the picker. -->
        <input
          v-model.trim="search"
          type="search"
          aria-label="Kompetenzen suchen"
          placeholder="Stichwort suchen, z. B. skizz"
          class="block w-full rounded-lg border border-slate-300 px-3 py-2 text-base sm:w-80"
          @keydown.enter.prevent
        />
        <label class="flex cursor-pointer items-center gap-2 text-sm text-slate-700">
          <input v-model="onlyChosen" type="checkbox" class="size-4 accent-teal-700" />
          nur ausgewählte zeigen
        </label>
      </div>
      <div
        class="mt-2 h-[calc(100dvh-24rem)] min-h-60 overflow-y-auto rounded-lg border border-slate-200"
        data-testid="competency-list"
      >
        <section v-for="section in visible" :key="section.key">
          <h3 class="sticky top-0 border-b border-slate-200 bg-slate-50 px-3 py-1.5 text-sm">
            <span class="font-medium">{{ section.number }} {{ section.title }}</span>
            <span class="block text-xs text-slate-500">
              <template v-if="catalogs.length > 1">{{ section.catalogTitle }}</template>
              <template v-if="catalogs.length > 1 && section.path"> › </template>
              {{ section.path }}
            </span>
          </h3>
          <ul>
            <li v-for="competency in section.competencies" :key="competency.id">
              <label class="flex cursor-pointer items-start gap-3 px-3 py-1.5 text-sm hover:bg-slate-50">
                <input
                  type="checkbox"
                  class="mt-0.5 size-4 shrink-0 accent-teal-700"
                  :checked="chosenIds.has(competency.id)"
                  @change="toggle(competency.id)"
                />
                <span class="min-w-0 wrap-anywhere">{{ competency.text }}</span>
              </label>
            </li>
          </ul>
        </section>
        <p v-if="visible.length === 0" class="px-3 py-2 text-sm text-slate-600">
          {{ search ? 'Keine Kompetenz passt zur Suche.' : 'Noch keine Kompetenz ausgewählt.' }}
        </p>
      </div>
    </template>
  </fieldset>
</template>
