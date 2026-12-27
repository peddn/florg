<script setup>
// Everything stored about one student, to be read, printed, saved as PDF
// or copied (concept P5). Covers all school years, whichever is active.
import { computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'

import ConfirmDialog from '../components/ConfirmDialog.vue'
import DocumentActions from '../components/DocumentActions.vue'
import ModalDialog from '../components/ModalDialog.vue'
import NoteForm from '../components/NoteForm.vue'
import StudentDocument from '../components/StudentDocument.vue'
import { formatDate, fullName } from '../format'
import { overviewText } from '../overviewText'
import { usePrintPage } from '../printPage'
import { useStudentOverviewStore } from '../stores/studentOverview'

const store = useStudentOverviewStore()
const route = useRoute()

const overview = computed(() => store.overview)
const error = ref(null)
// Whether every single observation is shown, printed and copied (P5b).
const details = ref(false)
const showNotes = ref(false)
const noteCount = computed(
  () => overview.value?.years.reduce((sum, year) => sum + year.notes.length, 0) ?? 0,
)

// The open window, or null: { type, note } with the types 'edit' and
// 'remove'. A new note has none yet.
const dialog = ref(null)
const busy = ref(false)
const noteError = ref(null)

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

function show(type, note = null) {
  noteError.value = null
  dialog.value = { type, note }
}

function close() {
  dialog.value = null
}

// Runs a change and closes the window if it worked.
async function run(request) {
  busy.value = true
  noteError.value = null
  const result = await request
  busy.value = false
  noteError.value = result.message
  if (result.ok) {
    close()
    showNotes.value = true
  }
}

function saveNote({ date, text }) {
  const { note } = dialog.value
  return run(note ? store.updateNote(note.id, { date, text }) : store.addNote({ date, text }))
}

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
        <div class="flex flex-wrap gap-x-5 gap-y-2">
          <label class="flex cursor-pointer items-center gap-2 font-medium">
            <input v-model="details" type="checkbox" class="size-4 accent-teal-700" />
            Einzelne Bewertungen zeigen
          </label>
          <label class="flex cursor-pointer items-center gap-2 font-medium">
            <input v-model="showNotes" type="checkbox" class="size-4 accent-teal-700" />
            Notizen zeigen ({{ noteCount }})
          </label>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <button
            type="button"
            class="rounded-lg border border-slate-300 bg-white px-4 py-2 font-medium hover:bg-slate-100 disabled:opacity-60"
            :disabled="!overview"
            @click="show('edit')"
          >
            Notiz schreiben
          </button>
          <DocumentActions
            :key="`${details} ${showNotes}`"
            :text="() => overviewText(overview, { details, notes: showNotes })"
            :disabled="!overview"
          />
        </div>
      </div>
      <p class="mt-2 text-sm text-slate-600">
        Gedruckt und kopiert wird, was hier zu sehen ist. Als PDF speichern: Drucken und dort „Als
        PDF speichern“ wählen.
      </p>
      <p
        v-if="showNotes && noteCount"
        class="mt-2 rounded-lg bg-amber-50 px-3 py-2 text-sm text-amber-900"
      >
        Prüfe vor dem Weitergeben, ob in den Notizen andere Schüler genannt sind.
      </p>
      <p v-if="error" class="mt-3 text-red-700" role="alert">{{ error }}</p>
      <p v-if="!overview && !error" class="mt-4 text-slate-500">Wird geladen …</p>
    </div>

    <StudentDocument
      v-if="overview"
      class="mt-4 rounded-xl border border-slate-200 bg-white p-5 shadow-sm sm:p-10 print:mt-0 print:border-0 print:p-0 print:shadow-none"
      :overview="overview"
      :details="details"
      :notes="showNotes"
      @edit-note="show('edit', $event)"
      @remove-note="show('remove', $event)"
    />

    <!-- A stray click must not throw away the text. -->
    <ModalDialog
      :open="dialog?.type === 'edit'"
      :title="dialog?.note ? 'Notiz ändern' : 'Notiz schreiben'"
      :description="overview && fullName(overview)"
      keep-open
      @update:open="close"
    >
      <NoteForm
        v-if="dialog?.type === 'edit'"
        :note="dialog.note"
        :dated="!dialog.note || dialog.note.block_id === null"
        :busy="busy"
        :error="noteError"
        @submit="saveNote"
        @cancel="close"
      />
    </ModalDialog>
    <ConfirmDialog
      :open="dialog?.type === 'remove'"
      title="Notiz löschen?"
      :message="
        dialog?.type === 'remove' ? `${formatDate(dialog.note.date)}: „${dialog.note.text}“` : ''
      "
      :busy="busy"
      :error="noteError"
      @confirm="run(store.removeNote(dialog.note.id))"
      @update:open="close"
    />
  </main>
</template>
