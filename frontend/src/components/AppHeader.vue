<script setup>
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import { useAuthStore } from '../stores/auth'
import { useSchoolYearsStore } from '../stores/schoolYears'
import BusyButton from './BusyButton.vue'

const auth = useAuthStore()
const schoolYears = useSchoolYearsStore()
const route = useRoute()
const router = useRouter()

// `below` names pages underneath a link, which highlight it too.

// First row: pages that do not depend on a school year.
const generalLinks = [
  { name: 'schoolYears', label: 'Schuljahre', below: [] },
  { name: 'subjects', label: 'Fächer', below: [] },
  { name: 'schoolClasses', label: 'Klassen', below: [] },
  { name: 'topicAreas', label: 'Themenbereiche', below: [] },
  { name: 'techniques', label: 'Arbeitstechniken', below: [] },
  { name: 'catalogs', label: 'Kataloge', below: ['catalog', 'ownCompetencies'] },
  { name: 'phrases', label: 'Zeugnissätze', below: [] },
]

// Second row: pages of the active school year. Their routes carry its id
// as `yearId`.
const yearLinks = [
  { name: 'week', label: 'Woche', below: ['rating'] },
  { name: 'students', label: 'Schüler', below: ['student'] },
  { name: 'learningGroups', label: 'Lerngruppen', below: ['learningGroup', 'annualPlan'] },
  { name: 'timetable', label: 'Stundenplan', below: [] },
  { name: 'schoolYear', label: 'Unterrichtsfreie Zeiten', below: [] },
]

function isLinkActive(link) {
  return route.name === link.name || link.below.includes(route.name)
}

const active = computed(() => schoolYears.active)

const linkClass = 'rounded-lg px-3 py-2 text-sm font-medium whitespace-nowrap'
const activeClass = 'bg-teal-50 text-teal-800'
const idleClass = 'text-slate-600 hover:bg-slate-100'

onMounted(() => {
  if (schoolYears.list === null) {
    schoolYears.loadList()
  }
})

// Opening a page of a school year makes that school year the active one.
// If the address names a school year that no longer exists, e.g. an old
// bookmark, the same page opens for the active school year instead.
watch(
  [() => route.params.yearId, () => schoolYears.list],
  ([yearId, list]) => {
    if (!yearId) {
      return
    }
    const id = Number(yearId)
    if (list === null || list.some((year) => year.id === id)) {
      schoolYears.setActive(id)
      return
    }
    schoolYears.ensureActive()
    if (schoolYears.active) {
      const link = yearLinks.find(isLinkActive)
      router.replace({ name: link?.name ?? 'schoolYears', params: { yearId: schoolYears.active.id } })
    } else {
      router.replace({ name: 'schoolYears' })
    }
  },
  { immediate: true },
)

// Choosing another school year stays on the same kind of page. A page
// underneath a link, e.g. one learning group, belongs to the old school
// year, so the list above it opens instead.
function chooseYear(event) {
  const id = Number(event.target.value)
  schoolYears.setActive(id)
  const link = yearLinks.find(isLinkActive)
  if (link) {
    router.push({ name: link.name, params: { yearId: id } })
  }
}

const error = ref(null)
const loggingOut = ref(false)

// Signs out this device only (rule L9).
async function logout() {
  error.value = null
  loggingOut.value = true
  const result = await auth.logout()
  loggingOut.value = false
  if (auth.isSignedIn) {
    error.value = result.message
  } else {
    await router.replace({ name: 'login' })
  }
}
</script>

<template>
  <header class="border-b border-slate-200 bg-white">
    <nav
      class="mx-auto flex max-w-6xl items-center gap-1 overflow-x-auto px-4 py-2"
      aria-label="Hauptnavigation"
    >
      <RouterLink
        :to="{ name: 'home' }"
        class="mr-3 text-xl font-semibold tracking-tight text-teal-700"
      >
        florg
      </RouterLink>
      <RouterLink
        v-for="link in generalLinks"
        :key="link.name"
        :to="{ name: link.name }"
        :class="[linkClass, isLinkActive(link) ? activeClass : idleClass]"
        :aria-current="isLinkActive(link) ? 'page' : undefined"
      >
        {{ link.label }}
      </RouterLink>

      <span class="grow" />

      <RouterLink :to="{ name: 'account' }" :class="[linkClass, route.name === 'account' ? activeClass : idleClass]">
        Konto
      </RouterLink>
      <BusyButton
        class="rounded-lg border border-slate-300 px-3 py-2 text-sm font-medium whitespace-nowrap text-slate-700 hover:bg-slate-100"
        :busy="loggingOut"
        @click="logout"
      >
        Abmelden
      </BusyButton>
    </nav>
    <p v-if="error" class="mx-auto max-w-6xl px-4 pb-2 text-right text-sm text-red-700" role="alert">
      {{ error }}
    </p>

    <!-- Everything in this row refers to the active school year. -->
    <nav
      v-if="active"
      class="border-t border-slate-200 bg-slate-50"
      aria-label="Aktives Schuljahr"
    >
      <div class="mx-auto flex max-w-6xl items-center gap-1 overflow-x-auto px-4 py-1.5">
        <label class="mr-2 flex items-center gap-2 text-sm font-medium text-slate-600">
          <span class="whitespace-nowrap">Schuljahr</span>
          <select
            :value="active.id"
            class="rounded-lg border border-slate-300 bg-white px-2 py-1.5 text-sm font-semibold text-slate-900"
            @change="chooseYear"
          >
            <option v-for="year in schoolYears.list" :key="year.id" :value="year.id">
              {{ year.name }}
            </option>
          </select>
        </label>
        <RouterLink
          v-for="link in yearLinks"
          :key="link.name"
          :to="{ name: link.name, params: { yearId: active.id } }"
          :class="[linkClass, isLinkActive(link) ? 'bg-white text-teal-800 shadow-sm' : idleClass]"
          :aria-current="isLinkActive(link) ? 'page' : undefined"
        >
          {{ link.label }}
        </RouterLink>
      </div>
    </nav>
  </header>
</template>
