<script setup>
// Report types and their phrases per section (concept, S1 to S7a).
import { computed, onMounted, ref } from 'vue'

import ConfirmDialog from '../components/ConfirmDialog.vue'
import ModalDialog from '../components/ModalDialog.vue'
import PhraseCopy from '../components/PhraseCopy.vue'
import PhraseExport from '../components/PhraseExport.vue'
import PhraseForm from '../components/PhraseForm.vue'
import PhraseImport from '../components/PhraseImport.vue'
import ReportTypeForm from '../components/ReportTypeForm.vue'
import { LEVEL_LABELS, countOf, reportPeriodLabel } from '../format'
import { usePhrasesStore } from '../stores/phrases'

const store = usePhrasesStore()

const loadError = ref(null)
const busy = ref(false)
const error = ref(null)
// The open window, or null: { type: 'createType' | 'editType' |
// 'deleteType' | 'phrases' | 'copy' | 'import' | 'export', section? }.
const dialog = ref(null)
// What the last import or copy did, or null.
const notice = ref(null)

onMounted(async () => {
  const result = await store.load()
  loadError.value = result.message
})

async function choose(event) {
  notice.value = null
  const result = await store.choose(Number(event.target.value))
  loadError.value = result.message
}

function show(type, section = null) {
  error.value = null
  notice.value = null
  dialog.value = { type, section }
}

function setOpen(open) {
  if (!open) {
    dialog.value = null
  }
}

const deleteMessage = computed(() => {
  const { name, phrase_count: phrases } = store.type ?? {}
  return phrases
    ? `„${name}“ wird mit ${countOf(phrases, 'Zeugnissatz', 'Zeugnissätzen')} gelöscht.`
    : `„${name}“ wird gelöscht.`
})

function filled(section) {
  return section.texts.filter(Boolean).length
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

function saveType(input) {
  return run(
    dialog.value.type === 'editType'
      ? store.updateType(store.typeId, input)
      : store.createType(input),
  )
}

async function copy(fromId) {
  busy.value = true
  error.value = null
  const result = await store.copyFrom(fromId)
  busy.value = false
  if (!result.ok) {
    error.value = result.message
    return
  }
  const { copied_count: copied } = result.data
  notice.value = copied
    ? `${countOf(copied, 'Satz', 'Sätze')} kopiert.`
    : 'Es gab keine leeren Stellen zu füllen.'
  dialog.value = null
}

function imported(count) {
  notice.value = `${countOf(count, 'Satz', 'Sätze')} importiert.`
  dialog.value = null
}

function savePhrases(texts) {
  return run(store.save(dialog.value.section, texts))
}
</script>

<template>
  <main class="mx-auto max-w-6xl p-4">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <h1 class="text-2xl font-semibold">Zeugnissätze</h1>
      <div class="flex flex-wrap gap-2">
        <button
          type="button"
          class="rounded-lg border border-slate-300 bg-white px-4 py-2 font-medium hover:bg-slate-100"
          @click="show('import')"
        >
          Importieren
        </button>
        <button
          v-if="store.types?.some((type) => type.phrase_count)"
          type="button"
          class="rounded-lg border border-slate-300 bg-white px-4 py-2 font-medium hover:bg-slate-100"
          @click="show('export')"
        >
          Exportieren
        </button>
        <button
          type="button"
          class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800"
          @click="show('createType')"
        >
          Zeugnisart anlegen
        </button>
      </div>
    </div>
    <p class="mt-1 max-w-3xl text-sm text-slate-600">
      Zu jedem Abschnitt deiner Kataloge schreibst du je Sternestufe einen Satz. Daraus setzt florg
      später die Zeugnistexte zusammen.
    </p>

    <p
      v-if="notice"
      class="mt-4 rounded-lg bg-teal-50 px-3 py-2 text-sm text-teal-900"
      role="status"
    >
      {{ notice }}
    </p>
    <p v-if="loadError" class="mt-4 text-red-700" role="alert">{{ loadError }}</p>
    <p v-else-if="store.types === null" class="mt-4 text-slate-500">Wird geladen …</p>
    <p v-else-if="store.types.length === 0" class="mt-4 text-slate-600">
      Es gibt noch keine Zeugnisart.
    </p>
    <template v-else>
      <section
        class="mt-4 flex flex-wrap items-end justify-between gap-3 rounded-xl border border-slate-200 bg-white p-4 shadow-sm"
      >
        <div>
          <label class="block text-sm font-medium text-slate-700">
            Zeugnisart
            <select
              :value="store.typeId"
              class="mt-1 block rounded-lg border border-slate-300 bg-white px-3 py-2 text-base font-semibold text-slate-900"
              @change="choose"
            >
              <option v-for="type in store.types" :key="type.id" :value="type.id">
                {{ type.name }}
              </option>
            </select>
          </label>
          <p v-if="store.type" class="mt-2 text-sm text-slate-600" data-testid="report-type">
            Zeitraum: {{ reportPeriodLabel(store.type.period) }} ·
            {{ countOf(store.type.sentence_count, 'Satz', 'Sätze') }} im Zeugnis · Abschnitte ab
            {{ countOf(store.type.min_observations, 'Bewertung', 'Bewertungen') }}
          </p>
        </div>
        <div class="flex flex-wrap gap-1">
          <button
            type="button"
            class="rounded-lg px-2 py-1 text-sm font-medium text-teal-800 hover:bg-teal-50"
            @click="show('copy')"
          >
            Sätze kopieren
          </button>
          <button
            type="button"
            class="rounded-lg px-2 py-1 text-sm font-medium text-teal-800 hover:bg-teal-50"
            aria-label="Zeugnisart ändern"
            @click="show('editType')"
          >
            Ändern
          </button>
          <button
            type="button"
            class="rounded-lg px-2 py-1 text-sm font-medium text-red-700 hover:bg-red-50"
            aria-label="Zeugnisart löschen"
            @click="show('deleteType')"
          >
            Löschen
          </button>
        </div>
      </section>

      <p v-if="store.catalogs === null" class="mt-4 text-slate-500">Wird geladen …</p>
      <p v-else-if="store.catalogs.length === 0" class="mt-4 text-slate-600">
        Es gibt noch keine Abschnitte. Importiere zuerst einen Lehrplan unter
        <RouterLink :to="{ name: 'catalogs' }" class="text-teal-800 underline">Kataloge</RouterLink>.
      </p>
      <div v-else>
        <section v-for="catalog in store.catalogs" :key="catalog.id" class="mt-6">
          <h2 class="text-lg font-semibold">{{ catalog.title }}</h2>
          <p class="text-sm text-slate-600">{{ catalog.version }}</p>
          <ul class="mt-3 grid gap-3">
            <li
              v-for="section in catalog.sections"
              :key="section.id"
              class="rounded-xl border border-slate-200 bg-white shadow-sm"
              data-testid="phrase-section"
            >
              <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-1 px-4 py-3">
                <h3 class="min-w-0 font-semibold wrap-anywhere">
                  <span class="mr-1 text-slate-500">{{ section.number }}</span>
                  {{ section.title }}
                </h3>
                <div class="ml-auto flex items-center gap-3 whitespace-nowrap">
                  <span
                    class="text-sm"
                    :class="filled(section) === 5 ? 'text-teal-800' : 'text-slate-500'"
                  >
                    {{ filled(section) }} von 5 Sätzen
                  </span>
                  <button
                    type="button"
                    class="rounded-lg border border-slate-300 px-3 py-1 text-sm font-medium hover:bg-slate-100"
                    :aria-label="`Sätze zu ${section.number} ${section.title} schreiben`"
                    @click="show('phrases', section)"
                  >
                    {{ filled(section) ? 'Sätze ändern' : 'Sätze schreiben' }}
                  </button>
                </div>
              </div>
              <!-- Sections without any phrase stay a single line. -->
              <dl v-if="filled(section)" class="border-t border-slate-200 px-4 py-2">
                <div
                  v-for="(text, index) in section.texts"
                  :key="index"
                  class="grid py-1 sm:grid-cols-[5.5rem_1fr]"
                >
                  <dt class="text-sm text-slate-500 sm:pt-0.5">{{ LEVEL_LABELS[index] }}</dt>
                  <dd class="min-w-0 wrap-anywhere" :class="text ? '' : 'text-slate-400'">
                    {{ text ?? 'noch kein Satz' }}
                  </dd>
                </div>
              </dl>
            </li>
          </ul>
        </section>
      </div>
    </template>

    <ModalDialog
      :open="dialog?.type === 'createType' || dialog?.type === 'editType'"
      :title="dialog?.type === 'editType' ? 'Zeugnisart ändern' : 'Neue Zeugnisart'"
      @update:open="setOpen"
    >
      <ReportTypeForm
        v-if="dialog"
        :type="dialog.type === 'editType' ? store.type : null"
        :busy="busy"
        :error="error"
        @submit="saveType"
        @cancel="setOpen(false)"
      />
    </ModalDialog>

    <ModalDialog
      :open="dialog?.type === 'phrases'"
      :title="`${dialog?.section?.number} ${dialog?.section?.title}`"
      :description="`Zeugnisart: ${store.type?.name}`"
      wide
      keep-open
      @update:open="setOpen"
    >
      <PhraseForm
        v-if="dialog"
        :section="dialog.section"
        :busy="busy"
        :error="error"
        @submit="savePhrases"
        @cancel="setOpen(false)"
      />
    </ModalDialog>

    <ModalDialog
      :open="dialog?.type === 'copy'"
      :title="`Sätze für „${store.type?.name}“ kopieren`"
      @update:open="setOpen"
    >
      <PhraseCopy
        v-if="dialog"
        :busy="busy"
        :error="error"
        @submit="copy"
        @cancel="setOpen(false)"
      />
    </ModalDialog>

    <ModalDialog
      :open="dialog?.type === 'import'"
      title="Zeugnissätze importieren"
      wide
      keep-open
      @update:open="setOpen"
    >
      <PhraseImport v-if="dialog" @imported="imported" @cancel="setOpen(false)" />
    </ModalDialog>

    <ModalDialog
      :open="dialog?.type === 'export'"
      title="Zeugnissätze exportieren"
      description="Die Datei enthält die Sätze der gewählten Zeugnisarten."
      @update:open="setOpen"
    >
      <PhraseExport v-if="dialog" @exported="setOpen(false)" @cancel="setOpen(false)" />
    </ModalDialog>

    <ConfirmDialog
      :open="dialog?.type === 'deleteType'"
      title="Zeugnisart löschen?"
      :message="deleteMessage"
      :busy="busy"
      :error="error"
      @confirm="run(store.removeType(store.typeId))"
      @update:open="setOpen"
    />
  </main>
</template>
