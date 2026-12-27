<script setup>
// Writes the report text of one student: choose sections and levels, let
// florg put the sentences together, edit and save (concept S8 to S12a).
// Rendered anew for every student, so it starts fresh.
import { computed, ref, watch } from 'vue'

import { useCopy } from '../clipboard'
import { countOf, formatDate, fullName } from '../format'
import { starCountsText } from '../overviewText'
import { useReportTextsStore } from '../stores/reportTexts'
import BusyButton from './BusyButton.vue'
import ConfirmDialog from './ConfirmDialog.vue'
import StarRating from './StarRating.vue'

const DEFAULT_LEVEL = 3

const props = defineProps({
  student: { type: Object, required: true },
  type: { type: Object, required: true },
  // Whether there is a student after this one.
  hasNext: { type: Boolean, default: false },
})
// Saved, and the next student is wanted.
const emit = defineEmits(['next'])

const store = useReportTextsStore()

const draft = computed(() => store.draft)
const loadError = ref(null)
// The chosen sections in the order of the sentences: [{ section_id, level }].
const choices = ref([])
// A finished text needs no sections, so they are folded in at first.
const showSections = ref(true)
const text = ref('')
const savedText = ref('')
// What is running: 'compose', 'save', 'next', 'remove' or null.
const busy = ref(null)
const error = ref(null)
// The open question: 'replace', 'remove' or null.
const question = ref(null)
const questionError = ref(null)

store.loadDraft(props.student.id).then((result) => {
  if (!result.current) {
    return
  }
  loadError.value = result.message
  if (result.ok) {
    choices.value = result.data.suggestion.map((choice) => ({ ...choice }))
    text.value = result.data.text ?? ''
    savedText.value = text.value
    showSections.value = !text.value
  }
})

const { copied, copy } = useCopy()
watch(text, () => {
  copied.value = null
})

const dirty = computed(() => text.value.trim() !== savedText.value)
defineExpose({ dirty })

const sectionsById = computed(
  () => new Map(draft.value.sections.map((section) => [section.id, section])),
)
const rows = computed(() =>
  choices.value.map((choice) => {
    const section = sectionsById.value.get(choice.section_id)
    return { choice, section, sentence: section.sentences[choice.level - 1] }
  }),
)
// The sections that can be added, by catalog.
const catalogs = computed(() => {
  const chosen = new Set(choices.value.map((choice) => choice.section_id))
  const found = new Map()
  for (const section of draft.value.sections.filter(({ id }) => !chosen.has(id))) {
    found.set(section.catalog_title, [...(found.get(section.catalog_title) ?? []), section])
  }
  return [...found]
})
const composable = computed(() => rows.value.some((row) => row.sentence))
// Forms without a wording for students called by their first name (S7).
const hasGaps = computed(() => /\[[^\]]*\/[^\]]*\]/.test(text.value))

// Adds a section where the order of the catalogs puts it (S11).
function add(event) {
  const section = sectionsById.value.get(Number(event.target.value))
  const order = [...sectionsById.value.keys()]
  const place = order.indexOf(section.id)
  const next = choices.value.findIndex((choice) => order.indexOf(choice.section_id) > place)
  choices.value.splice(next === -1 ? choices.value.length : next, 0, {
    section_id: section.id,
    level: section.level ?? DEFAULT_LEVEL,
  })
  event.target.value = ''
}

function move(index, by) {
  const [choice] = choices.value.splice(index, 1)
  choices.value.splice(index + by, 0, choice)
}

function ask(name) {
  questionError.value = null
  question.value = name
}

async function compose() {
  busy.value = 'compose'
  error.value = null
  const result = await store.compose(props.student.id, choices.value)
  busy.value = null
  question.value = null
  error.value = result.message
  if (result.ok) {
    text.value = result.data.text
  }
}

function askCompose() {
  if (text.value.trim()) {
    ask('replace')
  } else {
    compose()
  }
}

async function save(name) {
  busy.value = name
  error.value = null
  const saved = text.value.trim()
  const result = await store.save(props.student.id, saved)
  busy.value = null
  error.value = result.message
  if (result.ok) {
    savedText.value = saved
    if (name === 'next') {
      emit('next')
    }
  }
}

async function remove() {
  busy.value = 'remove'
  questionError.value = null
  const result = await store.remove(props.student.id)
  busy.value = null
  questionError.value = result.message
  if (result.ok) {
    question.value = null
    text.value = ''
    savedText.value = ''
    showSections.value = true
  }
}

const smallButton =
  'flex size-9 items-center justify-center rounded-lg text-slate-600 hover:bg-slate-100 disabled:opacity-30'
const secondaryClass =
  'rounded-lg border border-slate-300 bg-white px-4 py-2 font-medium hover:bg-slate-100'
const primaryClass = 'rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800'
</script>

<template>
  <p v-if="loadError" class="text-red-700" role="alert">{{ loadError }}</p>
  <p v-else-if="!draft" class="text-slate-500">Wird geladen …</p>
  <div v-else class="grid grid-cols-[minmax(0,1fr)] items-start gap-4 xl:grid-cols-[minmax(0,1fr)_19rem]">
    <div class="grid grid-cols-[minmax(0,1fr)] gap-4">
      <h2 class="text-xl font-semibold wrap-anywhere max-lg:sr-only">{{ fullName(student) }}</h2>

      <section class="rounded-xl border border-slate-200 bg-white shadow-sm">
        <div class="flex flex-wrap items-center justify-between gap-2 px-4 py-3">
          <h3 class="font-semibold">Abschnitte und Stufen</h3>
          <button
            type="button"
            class="rounded-lg px-2 py-1 text-sm font-medium text-teal-800 hover:bg-teal-50"
            :aria-expanded="showSections"
            @click="showSections = !showSections"
          >
            {{ showSections ? 'Ausblenden' : 'Anzeigen' }}
          </button>
        </div>
        <div v-if="showSections" class="border-t border-slate-200">
          <p v-if="rows.length === 0" class="px-4 py-3 text-slate-600">
            Kein Abschnitt hat im Zeitraum mindestens
            {{ countOf(type.min_observations, 'Bewertung', 'Bewertungen') }}. Füge Abschnitte von
            Hand hinzu.
          </p>
          <ol class="divide-y divide-slate-200">
            <li
              v-for="({ choice, section, sentence }, index) in rows"
              :key="section.id"
              class="px-4 py-3"
              data-testid="report-section"
            >
              <div class="flex flex-wrap items-center justify-between gap-x-4">
                <div class="min-w-0 basis-56 grow">
                  <h4 class="font-medium wrap-anywhere">
                    <span class="mr-1 text-slate-500">{{ section.number }}</span>
                    {{ section.title }}
                  </h4>
                  <p class="text-sm text-slate-600">
                    {{ starCountsText(section.stars) }}
                    <template v-if="section.level !== null && section.level !== choice.level">
                      · Vorschlag: {{ countOf(section.level, 'Stern', 'Sterne') }}
                    </template>
                  </p>
                </div>
                <div class="flex items-center">
                  <StarRating
                    v-model="choice.level"
                    class="-ml-2"
                    :label="`Stufe für ${section.number} ${section.title}`"
                  />
                  <button
                    type="button"
                    :class="smallButton"
                    :disabled="index === 0"
                    :aria-label="`${section.title} nach oben`"
                    @click="move(index, -1)"
                  >
                    ↑
                  </button>
                  <button
                    type="button"
                    :class="smallButton"
                    :disabled="index === rows.length - 1"
                    :aria-label="`${section.title} nach unten`"
                    @click="move(index, 1)"
                  >
                    ↓
                  </button>
                  <button
                    type="button"
                    :class="smallButton"
                    :aria-label="`${section.title} weglassen`"
                    @click="choices.splice(index, 1)"
                  >
                    ✕
                  </button>
                </div>
              </div>
              <p v-if="sentence" class="wrap-anywhere">{{ sentence }}</p>
              <p v-else class="text-sm text-amber-900">
                Zu dieser Stufe gibt es keinen Satz. Der Abschnitt fehlt dann im Text.
              </p>
            </li>
          </ol>
          <div
            class="flex flex-wrap items-center justify-between gap-3 border-t border-slate-200 px-4 py-3"
          >
            <select
              v-if="catalogs.length"
              aria-label="Abschnitt hinzufügen"
              class="max-w-full min-w-0 rounded-lg border border-slate-300 bg-white px-3 py-2"
              @change="add"
            >
              <option value="">Abschnitt hinzufügen …</option>
              <optgroup v-for="[title, sections] in catalogs" :key="title" :label="title">
                <option v-for="section in sections" :key="section.id" :value="section.id">
                  {{ section.number }} {{ section.title }} ({{ starCountsText(section.stars) }})
                </option>
              </optgroup>
            </select>
            <BusyButton
              class="ml-auto"
              :class="text.trim() ? secondaryClass : primaryClass"
              :busy="busy === 'compose'"
              :disabled="!composable"
              @click="askCompose"
            >
              Text erstellen
            </BusyButton>
          </div>
        </div>
      </section>

      <section class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
        <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
          <label for="report-text" class="font-semibold">Zeugnistext</label>
          <span
            v-if="copied"
            class="ml-auto text-sm font-medium"
            :class="copied.ok ? 'text-teal-800' : 'text-red-700'"
            role="status"
          >
            {{ copied.text }}
          </span>
          <button
            v-if="text.trim()"
            type="button"
            class="rounded-lg px-2 py-1 text-sm font-medium text-teal-800 hover:bg-teal-50"
            :class="{ 'ml-auto': !copied }"
            @click="copy(text.trim())"
          >
            Text kopieren
          </button>
        </div>
        <textarea
          id="report-text"
          v-model="text"
          rows="8"
          maxlength="5000"
          lang="de"
          spellcheck="true"
          class="mt-2 block w-full rounded-lg border border-slate-300 px-3 py-2 text-base"
        ></textarea>
        <p v-if="hasGaps" class="mt-2 text-sm text-amber-900">
          Ersetze noch die Stellen in eckigen Klammern. Dafür fehlt in den Zeugnissätzen eine Form
          für die Anrede „nur Vorname“.
        </p>
        <p v-if="error" class="mt-2 text-sm text-red-700" role="alert">{{ error }}</p>
        <div class="mt-3 flex flex-wrap items-center gap-2">
          <BusyButton
            v-if="hasNext"
            :class="primaryClass"
            :busy="busy === 'next'"
            :disabled="!text.trim()"
            @click="save('next')"
          >
            Speichern und weiter
          </BusyButton>
          <BusyButton
            :class="hasNext ? secondaryClass : primaryClass"
            :busy="busy === 'save'"
            :disabled="!dirty || !text.trim()"
            @click="save('save')"
          >
            Speichern
          </BusyButton>
          <span class="text-sm text-slate-600" role="status">
            {{ dirty ? 'Noch nicht gespeichert' : savedText ? 'Gespeichert' : '' }}
          </span>
          <button
            v-if="savedText"
            type="button"
            class="ml-auto rounded-lg px-4 py-2 font-medium text-red-700 hover:bg-red-50"
            @click="ask('remove')"
          >
            Text löschen
          </button>
        </div>
      </section>
    </div>

    <aside class="rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
      <h3 class="font-semibold">Notizen</h3>
      <p v-if="draft.notes.length === 0" class="mt-1 text-sm text-slate-600">
        Keine Notizen in diesem Zeitraum.
      </p>
      <ul v-else class="divide-y divide-slate-200">
        <li v-for="note in draft.notes" :key="note.id" class="py-2" data-testid="report-note">
          <p class="text-sm text-slate-600">
            {{ formatDate(note.date)
            }}<template v-if="note.learning_group_name">, {{ note.learning_group_name }}</template>
          </p>
          <p class="whitespace-pre-line wrap-anywhere">{{ note.text }}</p>
        </li>
      </ul>
    </aside>

    <ConfirmDialog
      :open="question === 'replace'"
      title="Text ersetzen?"
      message="Der neu erstellte Text ersetzt den Text im Feld."
      confirm-label="Ersetzen"
      :busy="busy === 'compose'"
      @confirm="compose"
      @update:open="question = null"
    />
    <ConfirmDialog
      :open="question === 'remove'"
      title="Zeugnistext löschen?"
      :message="`Der gespeicherte Text von ${fullName(student)} wird gelöscht.`"
      :busy="busy === 'remove'"
      :error="questionError"
      @confirm="remove"
      @update:open="question = null"
    />
  </div>
</template>
