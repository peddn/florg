<script setup>
// Sections and competencies the teacher wrote (concept, K7).
import { computed, onMounted, ref } from 'vue'

import BusyButton from '../components/BusyButton.vue'
import ConfirmDialog from '../components/ConfirmDialog.vue'
import ModalDialog from '../components/ModalDialog.vue'
import { countOf } from '../format'
import { useOwnCompetenciesStore } from '../stores/ownCompetencies'

const store = useOwnCompetenciesStore()

const loadError = ref(null)
const busy = ref(false)
const error = ref(null)
// The open window, or null: { type, section?, competency? } with the types
// 'section', 'competency', 'deleteSection' and 'deleteCompetency'. A new
// section has no `section`, a new competency no `competency`.
const dialog = ref(null)
// The entry of the open form.
const text = ref('')

onMounted(async () => {
  const result = await store.load()
  loadError.value = result.message
})

const formTitle = computed(() => {
  if (dialog.value?.type === 'section') {
    return dialog.value.section ? 'Abschnitt ändern' : 'Neuer Abschnitt'
  }
  return dialog.value?.competency ? 'Kompetenz ändern' : 'Neue Kompetenz'
})

const deleteMessage = computed(() => {
  const { type, section, competency } = dialog.value ?? {}
  if (type === 'deleteCompetency') {
    return `„${competency.text}“ wird gelöscht.`
  }
  const contents = [
    section?.competencies.length && 'allen Kompetenzen darin',
    section?.phrase_count && countOf(section.phrase_count, 'Zeugnissatz', 'Zeugnissätzen'),
  ].filter(Boolean)
  return contents.length
    ? `„${section.title}“ wird mit ${contents.join(' und ')} gelöscht.`
    : `„${section?.title}“ wird gelöscht.`
})

function show(type, entry = {}) {
  error.value = null
  text.value = (type === 'section' ? entry.section?.title : entry.competency?.text) ?? ''
  dialog.value = { type, ...entry }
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
  } else {
    error.value = result.message
  }
}

function save() {
  const { type, section, competency } = dialog.value
  if (type === 'section') {
    return run(
      section ? store.updateSection(section.id, text.value) : store.createSection(text.value),
    )
  }
  return run(
    competency
      ? store.updateCompetency(competency.id, text.value)
      : store.createCompetency(section.id, text.value),
  )
}

function remove() {
  const { type, section, competency } = dialog.value
  return run(
    type === 'deleteSection'
      ? store.removeSection(section.id)
      : store.removeCompetency(competency.id),
  )
}
</script>

<template>
  <main class="mx-auto max-w-6xl p-4">
    <RouterLink :to="{ name: 'catalogs' }" class="text-sm text-teal-800 underline">
      Alle Kataloge
    </RouterLink>
    <div class="mt-3 flex flex-wrap items-center justify-between gap-3">
      <h1 class="text-2xl font-semibold">Eigene Kompetenzen</h1>
      <button
        type="button"
        class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800"
        @click="show('section')"
      >
        Abschnitt anlegen
      </button>
    </div>
    <p class="mt-2 max-w-3xl text-sm text-slate-600">
      Kompetenzen, die in keinem Lehrplan stehen. Du kannst sie Themenbereichen und Lerneinheiten
      zuordnen wie alle anderen.
    </p>

    <p v-if="loadError" class="mt-4 text-red-700" role="alert">{{ loadError }}</p>
    <p v-else-if="store.sections === null" class="mt-4 text-slate-500">Wird geladen …</p>
    <p v-else-if="store.sections.length === 0" class="mt-4 text-slate-600">
      Es gibt noch keinen Abschnitt. Lege zuerst einen an, zum Beispiel „Arbeitshaltung“.
    </p>
    <div v-else class="mt-4 grid gap-4">
      <section
        v-for="section in store.sections"
        :key="section.id"
        class="rounded-xl border border-slate-200 bg-white shadow-sm"
      >
        <div
          class="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 border-b border-slate-200 px-4 py-3"
        >
          <h2 class="min-w-0 font-semibold wrap-anywhere">
            <span class="mr-1 text-slate-500">{{ section.number }}</span>
            {{ section.title }}
          </h2>
          <div class="ml-auto flex flex-wrap justify-end gap-1">
            <button
              type="button"
              class="rounded-lg border border-slate-300 px-3 py-1 text-sm font-medium hover:bg-slate-100"
              :aria-label="`Kompetenz in ${section.title} anlegen`"
              @click="show('competency', { section })"
            >
              Kompetenz anlegen
            </button>
            <button
              type="button"
              class="rounded-lg px-2 py-1 text-sm font-medium text-teal-800 hover:bg-teal-50"
              :aria-label="`${section.title} ändern`"
              @click="show('section', { section })"
            >
              Ändern
            </button>
            <button
              type="button"
              class="rounded-lg px-2 py-1 text-sm font-medium text-red-700 hover:bg-red-50"
              :aria-label="`${section.title} löschen`"
              @click="show('deleteSection', { section })"
            >
              Löschen
            </button>
          </div>
        </div>
        <p v-if="section.competencies.length === 0" class="px-4 py-3 text-sm text-slate-600">
          Noch keine Kompetenz.
        </p>
        <ul v-else class="divide-y divide-slate-100">
          <li
            v-for="competency in section.competencies"
            :key="competency.id"
            class="flex flex-wrap items-start justify-between gap-x-4 px-4 py-2"
          >
            <span class="min-w-0 basis-60 grow py-0.5 wrap-anywhere">{{ competency.text }}</span>
            <span class="ml-auto whitespace-nowrap">
              <button
                type="button"
                class="rounded-lg px-2 py-1 text-sm font-medium text-teal-800 hover:bg-teal-50"
                :aria-label="`„${competency.text}“ ändern`"
                @click="show('competency', { section, competency })"
              >
                Ändern
              </button>
              <button
                type="button"
                class="rounded-lg px-2 py-1 text-sm font-medium text-red-700 hover:bg-red-50"
                :aria-label="`„${competency.text}“ löschen`"
                @click="show('deleteCompetency', { section, competency })"
              >
                Löschen
              </button>
            </span>
          </li>
        </ul>
      </section>
    </div>

    <ModalDialog
      :open="dialog?.type === 'section' || dialog?.type === 'competency'"
      :title="formTitle"
      @update:open="setOpen"
    >
      <form class="grid gap-3" @submit.prevent="save">
        <label
          v-if="dialog?.type === 'section'"
          class="block text-sm font-medium text-slate-700"
        >
          Name
          <input
            v-model.trim="text"
            type="text"
            required
            maxlength="100"
            placeholder="z. B. Arbeitshaltung"
            class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
          />
        </label>
        <label v-else class="block text-sm font-medium text-slate-700">
          Die Schülerinnen und Schüler …
          <textarea
            v-model="text"
            required
            rows="3"
            maxlength="2000"
            placeholder="z. B. räumen ihren Arbeitsplatz selbständig auf."
            class="mt-1 block w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
          />
        </label>
        <p v-if="dialog?.competency" class="text-sm text-slate-600">
          Der neue Text gilt überall, wo die Kompetenz zugeordnet ist.
        </p>
        <p v-if="error" class="text-sm text-red-700" role="alert">{{ error }}</p>
        <div class="mt-2 flex justify-end gap-2">
          <button
            type="button"
            class="rounded-lg px-4 py-2 font-medium text-slate-600 hover:bg-slate-100"
            @click="setOpen(false)"
          >
            Abbrechen
          </button>
          <BusyButton
            type="submit"
            class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800"
            :busy="busy"
          >
            {{ (dialog?.type === 'section' ? dialog.section : dialog?.competency) ? 'Speichern' : 'Anlegen' }}
          </BusyButton>
        </div>
      </form>
    </ModalDialog>

    <ConfirmDialog
      :open="dialog?.type === 'deleteSection' || dialog?.type === 'deleteCompetency'"
      :title="dialog?.type === 'deleteSection' ? 'Abschnitt löschen?' : 'Kompetenz löschen?'"
      :message="deleteMessage"
      :busy="busy"
      :error="error"
      @confirm="remove"
      @update:open="setOpen"
    />
  </main>
</template>
