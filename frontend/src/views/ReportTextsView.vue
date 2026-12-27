<script setup>
// The report texts of a learning group: chooses report type and student
// (concept S7b to S12a). Both stand in the address.
import { computed, ref, watch } from 'vue'
import { onBeforeRouteLeave, onBeforeRouteUpdate, useRoute, useRouter } from 'vue-router'

import ConfirmDialog from '../components/ConfirmDialog.vue'
import ReportTextEditor from '../components/ReportTextEditor.vue'
import { formatShortDate, fullName, reportPeriodLabel } from '../format'
import { usePhrasesStore } from '../stores/phrases'
import { useReportTextsStore } from '../stores/reportTexts'

const store = useReportTextsStore()
const phrases = usePhrasesStore()
const route = useRoute()
const router = useRouter()

const error = ref(null)
const editor = ref(null)

const list = computed(() => store.list)
const students = computed(() => list.value?.students ?? [])
// Without a choice the first report type that has phrases.
const type = computed(() => {
  const types = phrases.types ?? []
  return (
    types.find(({ id }) => id === Number(route.query.art)) ??
    types.find((entry) => entry.phrase_count > 0) ??
    types[0] ??
    null
  )
})
const student = computed(
  () => students.value.find(({ id }) => id === Number(route.query.schueler)) ?? students.value[0],
)
const nextStudent = computed(() => students.value[students.value.indexOf(student.value) + 1])
const savedCount = computed(() => students.value.filter(({ text }) => text).length)

phrases.loadTypes().then((result) => {
  error.value = result.message
})

watch(
  () => [Number(route.params.groupId), type.value?.id],
  async ([groupId, typeId]) => {
    if (route.name !== 'reportTexts' || !typeId) {
      return
    }
    const result = await store.loadList(groupId, typeId)
    error.value = result.message
  },
  { immediate: true },
)

function open(typeId, studentId) {
  return router.push({ query: { art: typeId, schueler: studentId } })
}

// A refused change must not stay in the list to choose from.
async function choose(event, typeId, studentId) {
  const shown = event.target
  if (await open(typeId, studentId)) {
    shown.value = shown.name === 'type' ? type.value.id : student.value.id
  }
}

function openNext() {
  open(type.value.id, nextStudent.value.id)
}

// Leaving an unsaved text waits for an answer. `answer` resolves it.
const answer = ref(null)

function confirmLeaving() {
  if (!editor.value?.dirty) {
    return true
  }
  return new Promise((resolve) => {
    answer.value = resolve
  })
}

function leave(allowed) {
  answer.value?.(allowed)
  answer.value = null
}

onBeforeRouteUpdate(confirmLeaving)
onBeforeRouteLeave(confirmLeaving)
</script>

<template>
  <main class="mx-auto max-w-7xl p-4">
    <RouterLink
      :to="{ name: 'learningGroup', params: route.params }"
      class="text-sm text-teal-800 underline"
    >
      Zur Lerngruppe
    </RouterLink>
    <h1 class="mt-2 text-2xl font-semibold">Zeugnistexte</h1>
    <p v-if="list" class="text-slate-600">
      {{ list.learning_group_name }} · {{ list.subject_name }}
    </p>

    <p v-if="error" class="mt-4 text-red-700" role="alert">{{ error }}</p>
    <p v-if="phrases.types?.length === 0" class="mt-4 text-slate-600">
      Es gibt noch keine Zeugnisart. Lege sie unter
      <RouterLink :to="{ name: 'phrases' }" class="text-teal-800 underline">Zeugnissätze</RouterLink>
      an.
    </p>
    <template v-else-if="type">
      <div class="mt-4 flex flex-wrap items-end gap-x-4 gap-y-3">
        <label class="block text-sm font-medium text-slate-700">
          Zeugnisart
          <select
            name="type"
            :value="type.id"
            class="mt-1 block rounded-lg border border-slate-300 bg-white px-3 py-2 text-base text-slate-900"
            @change="choose($event, Number($event.target.value), student?.id)"
          >
            <option v-for="entry in phrases.types" :key="entry.id" :value="entry.id">
              {{ entry.name }}
            </option>
          </select>
        </label>
        <!-- On a phone instead of the list. -->
        <label
          v-if="student"
          class="block min-w-0 grow text-sm font-medium text-slate-700 lg:hidden"
        >
          Schüler
          <select
            name="student"
            :value="student.id"
            class="mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-base text-slate-900"
            @change="choose($event, type.id, Number($event.target.value))"
          >
            <option v-for="entry in students" :key="entry.id" :value="entry.id">
              {{ fullName(entry) }} ({{ entry.text ? 'gespeichert' : 'offen' }})
            </option>
          </select>
        </label>
        <RouterLink
          v-if="savedCount"
          :to="{ name: 'reportTextList', params: route.params, query: { art: type.id } }"
          class="ml-auto rounded-lg border border-slate-300 bg-white px-4 py-2 font-medium hover:bg-slate-100"
        >
          Alle Texte ausgeben
        </RouterLink>
      </div>
      <p class="mt-2 text-sm text-slate-600">
        Zeitraum: {{ reportPeriodLabel(type.period) }}
        <template v-if="list">
          · {{ savedCount }} von {{ students.length }} Texten gespeichert
        </template>
      </p>

      <p v-if="!list && !error" class="mt-4 text-slate-500">Wird geladen …</p>
      <p v-else-if="list && students.length === 0" class="mt-4 text-slate-600">
        Die Lerngruppe hat in diesem Zeitraum keine Schüler.
      </p>
      <div v-else-if="list" class="mt-4 gap-4 lg:grid lg:grid-cols-[15rem_minmax(0,1fr)]">
        <nav aria-label="Schüler" class="max-lg:hidden">
          <ul class="divide-y divide-slate-200 rounded-xl border border-slate-200 bg-white">
            <li v-for="entry in students" :key="entry.id">
              <RouterLink
                :to="{ query: { art: type.id, schueler: entry.id } }"
                class="flex items-baseline justify-between gap-2 px-3 py-2"
                :class="
                  entry.id === student.id ? 'bg-teal-50 font-semibold' : 'hover:bg-slate-50'
                "
                :aria-current="entry.id === student.id ? 'true' : undefined"
              >
                <span class="min-w-0 wrap-anywhere">
                  {{ fullName(entry) }}
                  <span v-if="entry.left_on" class="block text-xs font-normal text-slate-500">
                    bis {{ formatShortDate(entry.left_on, true) }}
                  </span>
                </span>
                <span
                  class="text-xs font-normal"
                  :class="entry.text ? 'text-teal-800' : 'text-slate-500'"
                >
                  {{ entry.text ? 'gespeichert' : 'offen' }}
                </span>
              </RouterLink>
            </li>
          </ul>
        </nav>
        <ReportTextEditor
          :key="`${store.groupId}/${type.id}/${student.id}`"
          ref="editor"
          :student="student"
          :type="type"
          :has-next="Boolean(nextStudent)"
          @next="openNext"
        />
      </div>
    </template>

    <ConfirmDialog
      :open="answer !== null"
      title="Änderungen verwerfen?"
      message="Der Zeugnistext ist noch nicht gespeichert."
      confirm-label="Verwerfen"
      @confirm="leave(true)"
      @update:open="leave(false)"
    />
  </main>
</template>
