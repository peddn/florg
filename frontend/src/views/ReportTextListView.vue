<script setup>
// All saved report texts of a learning group for one report type, to be
// printed, saved as PDF or copied (concept S13).
import { computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'

import DocumentActions from '../components/DocumentActions.vue'
import ReportTextDocument from '../components/ReportTextDocument.vue'
import { fullName } from '../format'
import { usePrintPage } from '../printPage'
import { reportListText } from '../reportListText'
import { useReportTextsStore } from '../stores/reportTexts'

const store = useReportTextsStore()
const route = useRoute()

const list = computed(() => store.list)
const error = ref(null)

const written = computed(() => list.value?.students.filter(({ text }) => text) ?? [])
const open = computed(() => list.value?.students.filter(({ text }) => !text) ?? [])

watch(
  () => [Number(route.params.groupId), Number(route.query.art)],
  async ([groupId, typeId]) => {
    if (route.name !== 'reportTextList') {
      return
    }
    // Without a report type the backend finds nothing and says so.
    const result = await store.loadList(groupId, typeId || 0)
    error.value = result.message
  },
  { immediate: true },
)

usePrintPage(() =>
  list.value
    ? `Zeugnistexte ${list.value.learning_group_name}, ${list.value.report_type_name} ${list.value.school_year_name}`
    : null,
)
</script>

<template>
  <main class="mx-auto max-w-4xl p-4 print:max-w-none print:p-0">
    <div class="print:hidden">
      <RouterLink
        :to="{ name: 'reportTexts', params: route.params, query: { art: route.query.art } }"
        class="text-sm text-teal-800 underline"
      >
        Zu den Zeugnistexten
      </RouterLink>
      <div class="mt-3 flex flex-wrap items-center justify-between gap-3">
        <p class="min-w-0 basis-60 grow text-sm text-slate-600">
          Als PDF speichern: Drucken und dort „Als PDF speichern“ wählen.
        </p>
        <DocumentActions
          :key="route.fullPath"
          :text="() => reportListText(list)"
          :disabled="written.length === 0"
        />
      </div>
      <p
        v-if="open.length"
        class="mt-3 rounded-lg bg-amber-50 px-3 py-2 text-sm text-amber-900"
        data-testid="open-texts"
      >
        Noch ohne Text und deshalb nicht dabei: {{ open.map(fullName).join(', ') }}.
      </p>
      <p v-if="error" class="mt-3 text-red-700" role="alert">{{ error }}</p>
      <p v-if="!list && !error" class="mt-4 text-slate-500">Wird geladen …</p>
      <p v-if="list && written.length === 0" class="mt-4 text-slate-600">
        Es ist noch kein Zeugnistext gespeichert.
      </p>
    </div>

    <ReportTextDocument
      v-if="written.length"
      class="mt-4 rounded-xl border border-slate-200 bg-white p-5 shadow-sm sm:p-10 print:mt-0 print:border-0 print:p-0 print:shadow-none"
      :list="list"
    />
  </main>
</template>
