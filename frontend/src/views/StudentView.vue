<script setup>
// Everything stored about one student, to be read, printed, saved as PDF
// or copied (concept P5). Covers all school years, whichever is active.
import { computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'

import DocumentActions from '../components/DocumentActions.vue'
import StudentDocument from '../components/StudentDocument.vue'
import { fullName } from '../format'
import { overviewText } from '../overviewText'
import { usePrintPage } from '../printPage'
import { useStudentOverviewStore } from '../stores/studentOverview'

const store = useStudentOverviewStore()
const route = useRoute()

const overview = computed(() => store.overview)
const error = ref(null)
// Whether every single observation is shown, printed and copied (P5b).
const details = ref(false)

watch(
  () => route.params.studentId,
  async (studentId) => {
    if (route.name !== 'student') {
      return
    }
    error.value = null
    const result = await store.load(Number(studentId))
    if (result.current) {
      error.value = result.message
    }
  },
  { immediate: true },
)

usePrintPage(() => (overview.value ? `Schülerübersicht ${fullName(overview.value)}` : null))
</script>

<template>
  <main class="mx-auto max-w-4xl p-4 print:max-w-none print:p-0">
    <div class="print:hidden">
      <RouterLink
        :to="{ name: 'students', params: { yearId: route.params.yearId } }"
        class="text-sm text-teal-800 underline"
      >
        Zu den Schülern
      </RouterLink>
      <div class="mt-3 flex flex-wrap items-center justify-between gap-3">
        <label class="flex cursor-pointer items-center gap-2 font-medium">
          <input v-model="details" type="checkbox" class="size-4 accent-teal-700" />
          Einzelne Bewertungen zeigen
        </label>
        <DocumentActions
          :key="String(details)"
          :text="() => overviewText(overview, details)"
          :disabled="!overview"
        />
      </div>
      <p class="mt-2 text-sm text-slate-600">
        Gedruckt und kopiert wird, was hier zu sehen ist. Als PDF speichern: Drucken und dort „Als
        PDF speichern“ wählen.
      </p>
      <p v-if="error" class="mt-3 text-red-700" role="alert">{{ error }}</p>
      <p v-if="!overview && !error" class="mt-4 text-slate-500">Wird geladen …</p>
    </div>

    <StudentDocument
      v-if="overview"
      class="mt-4 rounded-xl border border-slate-200 bg-white p-5 shadow-sm sm:p-10 print:mt-0 print:border-0 print:p-0 print:shadow-none"
      :overview="overview"
      :details="details"
    />
  </main>
</template>
