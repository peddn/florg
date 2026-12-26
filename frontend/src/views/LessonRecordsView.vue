<script setup>
// The records of a learning group in a period, to be printed, saved as PDF
// or copied (concept W7). The period stands in the address.
import { computed, reactive, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import RecordDocument from '../components/RecordDocument.vue'
import { usePrintPage } from '../printPage'
import { periodText, recordListText } from '../recordText'
import { useRecordListStore } from '../stores/recordList'

const store = useRecordListStore()
const route = useRoute()
const router = useRouter()

const list = computed(() => store.list)
const error = ref(null)
const form = reactive({ from: '', to: '' })
// What happened to the last attempt to copy, or null.
const copied = ref(null)

watch(
  () => [route.params.groupId, route.query.von, route.query.bis],
  async ([groupId, from, to]) => {
    if (route.name !== 'lessonRecords') {
      return
    }
    copied.value = null
    const result = await store.load(Number(groupId), from, to)
    if (!result.current) {
      return
    }
    error.value = result.message
    // What was chosen stays as it is, even outside the school year.
    form.from = from ?? result.data?.from ?? form.from
    form.to = to ?? result.data?.to ?? form.to
  },
  { immediate: true },
)

function choosePeriod() {
  router.replace({ query: { von: form.from || undefined, bis: form.to || undefined } })
}

usePrintPage(() =>
  list.value
    ? `Unterrichtsnachweis ${list.value.learning_group_name}, ${periodText(list.value)}`
    : null,
)

function print() {
  window.print()
}

async function copy() {
  try {
    await navigator.clipboard.writeText(recordListText(list.value))
    copied.value = { ok: true, text: 'Kopiert.' }
  } catch {
    copied.value = { ok: false, text: 'Der Browser hat das Kopieren nicht erlaubt.' }
  }
}

const inputClass = 'mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-base'
</script>

<template>
  <main class="mx-auto max-w-4xl p-4 print:max-w-none print:p-0">
    <div class="print:hidden">
      <RouterLink
        :to="{ name: 'learningGroup', params: route.params }"
        class="text-sm text-teal-800 underline"
      >
        Zur Lerngruppe
      </RouterLink>
      <div class="mt-3 flex flex-wrap items-end gap-3">
        <label class="min-w-36 flex-1 text-sm font-medium text-slate-700 sm:flex-none">
          Von
          <input v-model="form.from" type="date" :class="inputClass" @change="choosePeriod" />
        </label>
        <label class="min-w-36 flex-1 text-sm font-medium text-slate-700 sm:flex-none">
          Bis
          <input v-model="form.to" type="date" :class="inputClass" @change="choosePeriod" />
        </label>
        <div class="flex flex-wrap w-full gap-2 sm:ml-auto sm:w-auto">
          <button
            type="button"
            class="rounded-lg border border-slate-300 bg-white px-4 py-2 font-medium hover:bg-slate-100 disabled:opacity-60"
            :disabled="!list"
            @click="copy"
          >
            Kopieren
          </button>
          <button
            type="button"
            class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800 disabled:opacity-60"
            :disabled="!list"
            @click="print"
          >
            Drucken
          </button>
        </div>
      </div>
      <p class="mt-2 text-sm text-slate-600">
        Als PDF speichern: Drucken und dort „Als PDF speichern“ wählen.
        <span
          v-if="copied"
          class="font-medium"
          :class="copied.ok ? 'text-teal-800' : 'text-red-700'"
          role="status"
        >
          {{ copied.text }}
        </span>
      </p>
      <p v-if="error" class="mt-3 text-red-700" role="alert">{{ error }}</p>
      <p v-if="!list && !error" class="mt-4 text-slate-500">Wird geladen …</p>
    </div>

    <RecordDocument
      v-if="list"
      class="mt-4 rounded-xl border border-slate-200 bg-white p-5 shadow-sm sm:p-10 print:mt-0 print:border-0 print:p-0 print:shadow-none"
      :list="list"
      :year-id="route.params.yearId"
    />
  </main>
</template>
