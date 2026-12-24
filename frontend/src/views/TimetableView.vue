<script setup>
import { computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'

import ConfirmDialog from '../components/ConfirmDialog.vue'
import ModalDialog from '../components/ModalDialog.vue'
import NoticeMessage from '../components/NoticeMessage.vue'
import TimetableEditor from '../components/TimetableEditor.vue'
import TimetableForm from '../components/TimetableForm.vue'
import TimetableGrid from '../components/TimetableGrid.vue'
import { blockChangesText, formatDate, formatRange, today } from '../format'
import { useLearningGroupsStore } from '../stores/learningGroups'
import { useSchoolYearsStore } from '../stores/schoolYears'
import { useTimetablesStore } from '../stores/timetables'
import { toPlaces } from '../timetable'

const store = useTimetablesStore()
const learningGroups = useLearningGroupsStore()
const schoolYears = useSchoolYearsStore()
const route = useRoute()

const year = computed(() => schoolYears.active)
const loadError = ref(null)
const busy = ref(false)
const error = ref(null)
// What the last change did to the lesson blocks.
const notice = ref(null)

// The open window, or null: 'new', 'edit', 'lessons' or 'delete'.
const dialog = ref(null)

const selectedId = ref(null)
// The chosen timetable. Without a choice it is the one valid today, else
// the first one.
const selected = computed(() => {
  const list = store.list ?? []
  const day = today()
  return (
    list.find((table) => table.id === selectedId.value) ??
    list.find((table) => table.valid_from <= day && day <= table.valid_to) ??
    list[0] ??
    null
  )
})
// Changing a timetable that has started also changes days in the past.
const alreadyValid = computed(() => selected.value?.valid_from < today())
const places = computed(() => toPlaces(selected.value?.entries ?? []))

watch(
  () => route.params.yearId,
  async (yearId) => {
    if (!yearId) {
      return
    }
    dialog.value = null
    selectedId.value = null
    notice.value = null
    const id = Number(yearId)
    const [timetables, groups] = await Promise.all([store.load(id), learningGroups.load(id)])
    loadError.value = timetables.message ?? groups.message
  },
  { immediate: true },
)

function show(type) {
  error.value = null
  notice.value = null
  dialog.value = type
}

function setOpen(open) {
  if (!open) {
    dialog.value = null
  }
}

// Runs a change and closes the window if it worked.
async function run(request) {
  busy.value = true
  error.value = null
  const result = await request
  busy.value = false
  if (result.ok) {
    dialog.value = null
    // Creating answers with the new timetable around the changes.
    notice.value = blockChangesText(result.data.block_changes ?? result.data)
  } else {
    error.value = result.message
  }
  return result
}

async function create(input) {
  const result = await run(store.create(input))
  if (result.ok) {
    selectedId.value = result.data.id
  }
}

async function save(input) {
  const id = selected.value.id
  const result = await run(store.update(id, input))
  if (result.ok) {
    selectedId.value = id
  }
}

function saveLessons(entries) {
  return run(store.saveEntries(selected.value.id, entries))
}

function remove() {
  return run(store.remove(selected.value.id))
}

// What applies after the selected timetable has been deleted.
const removeMessage = computed(() => {
  if (!selected.value) {
    return ''
  }
  const index = store.list.findIndex((table) => table.id === selected.value.id)
  const previous = store.list[index - 1]
  const after = previous
    ? `Danach gilt „${previous.name}“ bis ${formatDate(selected.value.valid_to)}.`
    : 'In seinem Zeitraum gilt danach kein Stundenplan.'
  return `„${selected.value.name}“ wird mit allen Stunden gelöscht. ${after}`
})

const secondaryClass =
  'rounded-lg border border-slate-300 px-3 py-2 text-sm font-medium hover:bg-slate-100'
</script>

<template>
  <main class="mx-auto max-w-6xl p-4">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <h1 class="text-2xl font-semibold">Stundenplan</h1>
      <button
        v-if="store.list && year"
        type="button"
        class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800"
        @click="show('new')"
      >
        Stundenplan anlegen
      </button>
    </div>

    <NoticeMessage v-model="notice" />

    <p v-if="loadError" class="mt-4 text-red-700" role="alert">{{ loadError }}</p>
    <p
      v-else-if="store.list === null || learningGroups.list === null"
      class="mt-4 text-slate-500"
    >
      Wird geladen …
    </p>
    <p v-else-if="!selected" class="mt-4 text-slate-600">
      In diesem Schuljahr gibt es noch keinen Stundenplan.
    </p>

    <template v-else>
      <div class="mt-4 flex flex-wrap gap-2" role="group" aria-label="Stundenpläne">
        <button
          v-for="table in store.list"
          :key="table.id"
          type="button"
          class="rounded-lg border px-3 py-2 text-left text-sm"
          :class="
            table.id === selected.id
              ? 'border-teal-700 bg-teal-50 text-teal-900'
              : 'border-slate-200 bg-white hover:bg-slate-50'
          "
          :aria-pressed="table.id === selected.id"
          @click="selectedId = table.id"
        >
          <span class="block font-semibold">{{ table.name }}</span>
          <span class="block text-slate-600">
            {{ formatRange(table.valid_from, table.valid_to) }}
          </span>
        </button>
      </div>

      <div class="mt-4 flex flex-wrap items-center justify-between gap-3">
        <p class="text-sm text-slate-600" data-testid="cycle">
          <template v-if="selected.cycle_length === 2">
            A- und B-Woche im Wechsel. Die Woche ab
            {{ formatDate(selected.cycle_anchor_date) }} ist eine A-Woche.
          </template>
          <template v-else>Jede Woche ist gleich.</template>
        </p>
        <div class="flex flex-wrap gap-2">
          <button type="button" :class="secondaryClass" @click="show('lessons')">
            Stunden bearbeiten
          </button>
          <button type="button" :class="secondaryClass" @click="show('edit')">Ändern</button>
          <button
            type="button"
            class="rounded-lg px-3 py-2 text-sm font-medium text-red-700 hover:bg-red-50"
            @click="show('delete')"
          >
            Löschen
          </button>
        </div>
      </div>

      <TimetableGrid class="mt-3 shadow-sm" :places="places" :groups="learningGroups.list" />
    </template>

    <template v-if="year">
      <ModalDialog
        :open="dialog === 'new'"
        title="Neuer Stundenplan"
        description="Er gilt, bis der nächste Stundenplan beginnt oder das Schuljahr endet."
        @update:open="setOpen"
      >
        <TimetableForm
          :sources="store.list ?? []"
          :year="year"
          :school-weeks="store.schoolWeeks"
          :busy="busy"
          :error="error"
          @submit="create"
          @cancel="setOpen(false)"
        />
      </ModalDialog>

      <ModalDialog
        :open="dialog === 'edit'"
        title="Stundenplan ändern"
        @update:open="setOpen"
      >
        <p v-if="alreadyValid" class="mb-3 rounded-lg bg-amber-50 px-3 py-2 text-sm text-amber-900">
          Dieser Stundenplan gilt schon seit {{ formatDate(selected.valid_from) }}. Eine Änderung
          wirkt auch auf vergangene Tage. Lege für einen Wechsel einen neuen Stundenplan an.
        </p>
        <TimetableForm
          :timetable="selected"
          :year="year"
          :school-weeks="store.schoolWeeks"
          :busy="busy"
          :error="error"
          @submit="save"
          @cancel="setOpen(false)"
        />
      </ModalDialog>
    </template>

    <!-- A stray click must not throw away the changes. -->
    <ModalDialog
      :open="dialog === 'lessons'"
      :title="`Stunden von „${selected?.name}“`"
      description="Wähle eine Lerngruppe und klicke dann auf ihre Stunden. Ein zweiter Klick macht die Stunde wieder frei."
      wide
      keep-open
      @update:open="setOpen"
    >
      <p v-if="alreadyValid" class="mb-3 rounded-lg bg-amber-50 px-3 py-2 text-sm text-amber-900">
        Dieser Stundenplan gilt schon seit {{ formatDate(selected.valid_from) }}. Eine Änderung
        wirkt auch auf vergangene Tage. Lege für einen Wechsel einen neuen Stundenplan an.
      </p>
      <p v-if="learningGroups.list?.length === 0" class="text-slate-700">
        Lege zuerst unter
        <RouterLink
          :to="{ name: 'learningGroups', params: { yearId: route.params.yearId } }"
          class="text-teal-800 underline"
        >
          Lerngruppen
        </RouterLink>
        eine Lerngruppe an.
      </p>
      <TimetableEditor
        v-else
        :timetable="selected"
        :groups="learningGroups.list"
        :busy="busy"
        :error="error"
        @submit="saveLessons"
        @cancel="setOpen(false)"
      />
    </ModalDialog>

    <ConfirmDialog
      :open="dialog === 'delete'"
      title="Stundenplan löschen?"
      :message="removeMessage"
      :busy="busy"
      :error="error"
      @confirm="remove"
      @update:open="setOpen"
    />
  </main>
</template>
