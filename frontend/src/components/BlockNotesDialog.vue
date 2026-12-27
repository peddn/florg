<script setup>
// The notes of a lesson block in a window: read, write, change and delete
// (concept B8a, B8c). Rendered only while it is open, so it starts fresh
// every time.
import { computed, onMounted, ref } from 'vue'

import { fullName } from '../format'
import { useBlockNotesStore } from '../stores/blockNotes'
import ConfirmDialog from './ConfirmDialog.vue'
import ModalDialog from './ModalDialog.vue'
import NoteForm from './NoteForm.vue'

const props = defineProps({
  blockId: { type: Number, required: true },
  // Names the block below the title.
  description: { type: String, required: true },
  // Only the notes of this student. Without it, those of all.
  student: { type: Object, default: null },
})
// `changed` tells that a note was saved or deleted.
const emit = defineEmits(['close', 'changed'])

const store = useBlockNotesStore()

const loadError = ref(null)
const busy = ref(false)
const error = ref(null)
// The note that is being changed, or about to be deleted.
const editing = ref(null)
const removing = ref(null)

const notes = computed(() =>
  (store.notes ?? []).filter(
    (note) => props.student === null || note.student_id === props.student.id,
  ),
)

onMounted(async () => {
  const result = await store.load(props.blockId)
  loadError.value = result.message
})

function nameOf(note) {
  return fullName(store.students.find((student) => student.id === note.student_id))
}

function edit(note) {
  error.value = null
  editing.value = note
}

function askRemove(note) {
  error.value = null
  removing.value = note
}

async function run(request) {
  busy.value = true
  error.value = null
  const result = await request
  busy.value = false
  error.value = result.message
  if (result.ok) {
    emit('changed')
  }
  return result.ok
}

async function save(input) {
  const request = editing.value
    ? store.update(editing.value.id, input.text)
    : store.add(props.student?.id ?? input.student_id, input.text)
  if (await run(request)) {
    emit('close')
  }
}

async function remove() {
  if (await run(store.remove(removing.value.id))) {
    removing.value = null
  }
}
</script>

<template>
  <!-- A stray click must not throw away the text. -->
  <ModalDialog
    :open="removing === null"
    :title="student ? `Notizen zu ${fullName(student)}` : 'Notizen'"
    :description="description"
    keep-open
    @update:open="emit('close')"
  >
    <p v-if="loadError" class="text-red-700" role="alert">{{ loadError }}</p>
    <p v-else-if="store.notes === null" class="text-slate-500">Wird geladen …</p>
    <template v-else>
      <ul v-if="notes.length && !editing" class="mb-5 divide-y divide-slate-200" data-testid="notes">
        <li v-for="note in notes" :key="note.id" class="py-2 first:pt-0">
          <p v-if="!student" class="font-medium wrap-anywhere">{{ nameOf(note) }}</p>
          <p class="whitespace-pre-line wrap-anywhere">{{ note.text }}</p>
          <div class="-ml-2 flex gap-2 text-sm font-medium">
            <button
              type="button"
              class="rounded-lg px-2 py-1 text-teal-800 hover:bg-teal-50"
              @click="edit(note)"
            >
              Ändern
            </button>
            <button
              type="button"
              class="rounded-lg px-2 py-1 text-red-700 hover:bg-red-50"
              @click="askRemove(note)"
            >
              Löschen
            </button>
          </div>
        </li>
      </ul>
      <p v-if="editing && !student" class="mb-3 font-medium">{{ nameOf(editing) }}</p>
      <NoteForm
        :key="editing?.id ?? 'new'"
        :note="editing"
        :students="student || editing ? null : store.students"
        :busy="busy"
        :error="error"
        @submit="save"
        @cancel="editing ? edit(null) : emit('close')"
      />
    </template>
  </ModalDialog>

  <ConfirmDialog
    :open="removing !== null"
    title="Notiz löschen?"
    :message="removing ? `${nameOf(removing)}: „${removing.text}“` : ''"
    :busy="busy"
    :error="error"
    @confirm="remove"
    @update:open="askRemove(null)"
  />
</template>
