<script setup>
import { computed, onMounted, reactive, ref } from 'vue'

import BusyButton from '../components/BusyButton.vue'
import CompetencyPicker from '../components/CompetencyPicker.vue'
import ConfirmDialog from '../components/ConfirmDialog.vue'
import ModalDialog from '../components/ModalDialog.vue'
import TabPanes from '../components/TabPanes.vue'
import TechniquePicker from '../components/TechniquePicker.vue'
import { useCatalogsStore } from '../stores/catalogs'
import { useTechniquesStore, useTopicAreasStore } from '../stores/masterData'

const store = useTopicAreasStore()
const catalogs = useCatalogsStore()
const techniques = useTechniquesStore()

const loadError = ref(null)
const busy = ref(false)
const error = ref(null)
// The open window, or null: { type: 'edit' | 'delete', topicArea }.
// `topicArea` is null while a new one is created.
const dialog = ref(null)
const form = reactive({ name: '', competency_ids: [], technique_ids: [] })

const tab = ref('techniques')
const tabs = computed(() => [
  { value: 'techniques', label: `Arbeitstechniken (${form.technique_ids.length})` },
  { value: 'competencies', label: `Kompetenzen (${form.competency_ids.length})` },
])

onMounted(async () => {
  const [areas, trees, all] = await Promise.all([
    store.load(),
    catalogs.loadTrees(),
    techniques.load(),
  ])
  loadError.value = areas.message ?? trees.message ?? all.message
})

function showForm(topicArea = null) {
  error.value = null
  form.name = topicArea?.name ?? ''
  form.competency_ids = [...(topicArea?.competency_ids ?? [])]
  form.technique_ids = [...(topicArea?.technique_ids ?? [])]
  tab.value = 'techniques'
  dialog.value = { type: 'edit', topicArea }
}

function showDelete(topicArea) {
  error.value = null
  dialog.value = { type: 'delete', topicArea }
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
  const topicArea = dialog.value.topicArea
  return run(topicArea ? store.update(topicArea.id, { ...form }) : store.create({ ...form }))
}

function remove() {
  return run(store.remove(dialog.value.topicArea.id))
}
</script>

<template>
  <main class="mx-auto max-w-6xl p-4">
    <div class="flex items-center justify-between gap-3">
      <h1 class="text-2xl font-semibold">Themenbereiche</h1>
      <button
        type="button"
        class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800"
        @click="showForm()"
      >
        Themenbereich anlegen
      </button>
    </div>
    <p class="mt-1 max-w-2xl text-sm text-slate-600">
      Themenbereiche gelten für alle Schuljahre und Lerngruppen. Im Jahresplan ordnest du jede
      Lerneinheit einem Themenbereich zu.
    </p>

    <p v-if="loadError" class="mt-4 text-red-700" role="alert">{{ loadError }}</p>
    <p
      v-else-if="store.list === null || catalogs.trees === null || techniques.list === null"
      class="mt-4 text-slate-500"
    >
      Wird geladen …
    </p>
    <p v-else-if="store.list.length === 0" class="mt-4 text-slate-600">
      Es gibt noch keinen Themenbereich.
    </p>
    <div
      v-else
      class="mt-4 max-w-2xl relative overflow-x-auto rounded-xl border border-slate-200 bg-white shadow-sm"
    >
      <table class="w-full text-left">
        <thead class="border-b border-slate-200 text-sm text-slate-500">
          <tr>
            <th scope="col" class="px-4 py-2 font-medium">Name</th>
            <th scope="col" class="px-4 py-2 text-right font-medium">Arbeitstechniken</th>
            <th scope="col" class="px-4 py-2 text-right font-medium">Kompetenzen</th>
            <th scope="col" class="px-4 py-2"><span class="sr-only">Aktionen</span></th>
          </tr>
        </thead>
        <tbody class="divide-y divide-slate-200">
          <tr v-for="topicArea in store.list" :key="topicArea.id">
            <td class="px-4 py-3 font-medium">{{ topicArea.name }}</td>
            <td class="px-4 py-3 text-right tabular-nums">
              {{ topicArea.technique_ids.length }}
            </td>
            <td class="px-4 py-3 text-right tabular-nums">
              {{ topicArea.competency_ids.length }}
            </td>
            <td class="px-4 py-3 text-right whitespace-nowrap">
              <button
                type="button"
                class="rounded-lg px-2 py-1 text-sm font-medium text-teal-800 hover:bg-teal-50"
                :aria-label="`${topicArea.name} ändern`"
                @click="showForm(topicArea)"
              >
                Ändern
              </button>
              <button
                type="button"
                class="rounded-lg px-2 py-1 text-sm font-medium text-red-700 hover:bg-red-50"
                :aria-label="`${topicArea.name} löschen`"
                @click="showDelete(topicArea)"
              >
                Löschen
              </button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <ModalDialog
      :open="dialog?.type === 'edit'"
      :title="dialog?.topicArea ? 'Themenbereich ändern' : 'Neuer Themenbereich'"
      wide
      keep-open
      @update:open="setOpen"
    >
      <form class="grid grid-cols-1 gap-3" @submit.prevent="save">
        <label class="block text-sm font-medium text-slate-700">
          Name
          <input
            v-model.trim="form.name"
            type="text"
            required
            maxlength="100"
            placeholder="z. B. Holz"
            class="mt-1 block w-full rounded-lg sm:w-80 border border-slate-300 px-3 py-2 text-base"
          />
        </label>
        <TabPanes v-model="tab" :tabs="tabs" label="Vorauswahl">
          <template #techniques>
            <TechniquePicker v-model="form.technique_ids" />
          </template>
          <template #competencies>
            <CompetencyPicker v-model="form.competency_ids" :catalogs="catalogs.trees" />
          </template>
        </TabPanes>
        <p class="text-sm text-slate-600">
          Neue Lerneinheiten starten mit dieser Auswahl. Bestehende bleiben, wie sie sind.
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
            {{ dialog?.topicArea ? 'Speichern' : 'Anlegen' }}
          </BusyButton>
        </div>
      </form>
    </ModalDialog>

    <ConfirmDialog
      :open="dialog?.type === 'delete'"
      title="Themenbereich löschen?"
      :message="`„${dialog?.topicArea?.name}“ wird gelöscht.`"
      :busy="busy"
      :error="error"
      @confirm="remove"
      @update:open="setOpen"
    />
  </main>
</template>
