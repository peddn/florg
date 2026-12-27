<script setup>
// Rates a held lesson block: stars for up to three competencies and every
// student who was there (concept B1 to B9). A phone shows one competency
// after the other, wide screens show all side by side.
import { computed, reactive, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import BlockNotesDialog from '../components/BlockNotesDialog.vue'
import BusyButton from '../components/BusyButton.vue'
import ConfirmDialog from '../components/ConfirmDialog.vue'
import StarRating from '../components/StarRating.vue'
import { countOf, formatDate, fullName, periodRange } from '../format'
import { useBlockNotesStore } from '../stores/blockNotes'
import { useRatingStore } from '../stores/rating'

const MAX_FOCUS = 3
const DEFAULT_STARS = 3

const store = useRatingStore()
const blockNotes = useBlockNotesStore()
const route = useRoute()
const router = useRouter()

const rating = computed(() => store.rating)
// Whether the choice and the stars below belong to the loaded rating.
const ready = ref(false)
const loadError = ref(null)
const error = ref(null)
const saving = ref(false)
const removing = ref(false)
const askRemove = ref(false)
const removeError = ref(null)

// Ids of the chosen competencies.
const focusIds = ref([])
// Whether the list to choose from is open.
const choosing = ref(false)
// Place of the competency a phone shows.
const current = ref(0)
// The student whose notes are open, or null.
const noteStudent = ref(null)
// Stars that differ from the default, by `keyOf`.
const stars = reactive(new Map())

const keyOf = (competencyId, studentId) => `${competencyId}/${studentId}`

watch(
  () => route.params.blockId,
  async (blockId) => {
    if (route.name !== 'rating') {
      return
    }
    ready.value = false
    loadError.value = null
    error.value = null
    noteStudent.value = null
    const [result, notes] = await Promise.all([
      store.load(Number(blockId)),
      blockNotes.load(Number(blockId)),
    ])
    if (!result.current) {
      return
    }
    loadError.value = result.message ?? notes.message
    if (loadError.value) {
      return
    }
    focusIds.value = [...result.data.focus_ids]
    choosing.value = focusIds.value.length === 0
    current.value = 0
    stars.clear()
    for (const row of result.data.observations) {
      stars.set(keyOf(row.competency_id, row.student_id), row.stars)
    }
    ready.value = true
  },
  { immediate: true },
)

const focus = computed(() =>
  rating.value.competencies.filter((competency) => focusIds.value.includes(competency.id)),
)
const isLast = computed(() => current.value >= focus.value.length - 1)

// Another choice starts with the first competency again.
watch(focusIds, () => {
  current.value = 0
})

function starsOf(competencyId, studentId) {
  return stars.get(keyOf(competencyId, studentId)) ?? DEFAULT_STARS
}

const deviations = computed(
  () =>
    focus.value
      .flatMap(({ id }) => rating.value.students.map((student) => starsOf(id, student.id)))
      .filter((value) => value !== DEFAULT_STARS).length,
)

const deviates = (studentId) =>
  focus.value.some(({ id }) => starsOf(id, studentId) !== DEFAULT_STARS)
const noteCount = (studentId) =>
  blockNotes.notes.filter((note) => note.student_id === studentId).length
// Deviating students without a note yet: a reminder, never a duty (B8c).
const unexplained = computed(
  () => rating.value.students.filter(({ id }) => deviates(id) && noteCount(id) === 0).length,
)

const blockText = computed(
  () =>
    `${rating.value.learning_group_name}, ${formatDate(rating.value.date)}, ${periodRange(rating.value)}`,
)

// Students who count as present only since the block was rated (D-O6).
const added = computed(() => {
  const rated = new Set(rating.value.observations.map((row) => row.student_id))
  return rating.value.rated ? rating.value.students.filter(({ id }) => !rated.has(id)) : []
})
// Rated competencies that are no longer chosen lose their stars.
const dropped = computed(
  () =>
    rating.value.rated && rating.value.focus_ids.some((id) => !focusIds.value.includes(id)),
)

// The class only matters in a group of several classes.
const severalClasses = computed(
  () => new Set(rating.value.students.map((student) => student.school_class_name)).size > 1,
)

const weekLink = computed(() => ({
  name: 'week',
  params: { yearId: route.params.yearId, date: rating.value?.date },
  hash: rating.value ? `#block-${store.blockId}` : '',
}))

function noteLabel(studentId) {
  const count = noteCount(studentId)
  if (count > 0) {
    return countOf(count, 'Notiz', 'Notizen')
  }
  return deviates(studentId) ? 'Notiz schreiben' : 'Notiz'
}

function noteClass(studentId) {
  if (noteCount(studentId) > 0) {
    return 'font-medium text-teal-800 hover:bg-teal-50'
  }
  return deviates(studentId)
    ? 'bg-amber-100 font-medium text-amber-900 hover:bg-amber-200'
    : 'font-normal text-slate-500 hover:bg-slate-100'
}

async function save() {
  saving.value = true
  error.value = null
  const observations = focus.value.flatMap((competency) =>
    rating.value.students.map((student) => ({
      student_id: student.id,
      competency_id: competency.id,
      stars: starsOf(competency.id, student.id),
    })),
  )
  const result = await store.save(observations)
  saving.value = false
  error.value = result.message
  if (result.ok) {
    router.push(weekLink.value)
  }
}

async function remove() {
  removing.value = true
  removeError.value = null
  const result = await store.remove()
  removing.value = false
  removeError.value = result.message
  if (result.ok) {
    askRemove.value = false
    router.push(weekLink.value)
  }
}

function step(by) {
  current.value += by
  window.scrollTo({ top: 0 })
}

const secondaryClass =
  'rounded-lg border border-slate-300 bg-white px-4 py-2 font-medium hover:bg-slate-100'
const primaryClass = 'rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800'
</script>

<template>
  <main class="mx-auto max-w-6xl p-4">
    <RouterLink :to="weekLink" class="text-sm text-teal-800 underline">Zur Woche</RouterLink>
    <p v-if="loadError" class="mt-3 text-red-700" role="alert">{{ loadError }}</p>
    <p v-else-if="!ready" class="mt-3 text-slate-500">Wird geladen …</p>

    <template v-else>
      <h1 class="mt-2 text-2xl font-semibold wrap-anywhere">
        {{ rating.learning_group_name }} bewerten
      </h1>
      <p class="text-slate-600">
        {{ formatDate(rating.date) }}, {{ periodRange(rating) }}, {{ rating.learning_unit_name }}
      </p>
      <p v-if="rating.absent_count" class="text-sm text-slate-600">
        {{ countOf(rating.absent_count, 'Schüler fehlt und wird', 'Schüler fehlen und werden') }}
        nicht bewertet.
      </p>

      <p v-if="rating.students.length === 0" class="mt-4 text-slate-600">
        In diesem Block war niemand da.
      </p>
      <p v-else-if="rating.competencies.length === 0" class="mt-4 text-slate-600">
        Die Lerneinheit hat noch keine Kompetenzen. Ordne sie im
        <RouterLink
          :to="{
            name: 'annualPlan',
            params: { yearId: route.params.yearId, groupId: rating.learning_group_id },
          }"
          class="text-teal-800 underline"
          >Jahresplan</RouterLink
        >
        zu.
      </p>

      <template v-else>
        <fieldset
          v-if="choosing"
          class="mt-4 rounded-xl border border-slate-200 bg-white p-4"
          data-testid="focus-choice"
        >
          <legend class="sr-only">Kompetenzen wählen</legend>
          <p class="font-medium" aria-hidden="true">
            Welche Kompetenzen bewertest du?
            <span class="font-normal whitespace-nowrap text-slate-500">
              {{ focusIds.length }} von höchstens {{ MAX_FOCUS }}
            </span>
          </p>
          <div class="mt-2 grid gap-2 lg:grid-cols-2">
            <label
              v-for="competency in rating.competencies"
              :key="competency.id"
              class="flex gap-3 rounded-lg border p-3 text-sm"
              :class="[
                focusIds.includes(competency.id)
                  ? 'border-teal-700 bg-teal-50'
                  : 'border-slate-300',
                focusIds.length >= MAX_FOCUS && !focusIds.includes(competency.id)
                  ? 'opacity-50'
                  : 'cursor-pointer',
              ]"
            >
              <input
                v-model="focusIds"
                type="checkbox"
                :value="competency.id"
                :disabled="focusIds.length >= MAX_FOCUS && !focusIds.includes(competency.id)"
                class="mt-0.5 size-4 shrink-0 accent-teal-700"
              />
              <span class="min-w-0 wrap-anywhere">
                <span class="block text-xs text-slate-600">
                  {{ competency.number }} {{ competency.section_title }}
                </span>
                {{ competency.text }}
              </span>
            </label>
          </div>
          <p v-if="dropped" class="mt-3 text-sm text-amber-900">
            Beim Speichern entfallen die Sterne der abgewählten Kompetenz.
          </p>
          <button
            type="button"
            class="mt-3 disabled:opacity-60"
            :class="primaryClass"
            :disabled="focusIds.length === 0"
            @click="choosing = false"
          >
            Weiter zu den Sternen
          </button>
        </fieldset>

        <template v-else>
          <p
            v-if="added.length"
            class="mt-3 rounded-lg bg-amber-50 px-3 py-2 text-sm text-amber-900"
          >
            Noch ohne Sterne in diesem Block: {{ added.map(fullName).join(', ') }}. Beim Speichern
            gelten die Sterne, die hier stehen.
          </p>
          <div class="mt-4 rounded-xl border border-slate-200 bg-white">
            <!-- On a phone: the competency whose stars are shown. -->
            <div class="border-b border-slate-200 p-3 lg:hidden" data-testid="current-focus">
              <p class="flex justify-between gap-2 text-xs text-slate-600">
                <span>{{ focus[current].number }} {{ focus[current].section_title }}</span>
                <span v-if="focus.length > 1" class="font-semibold whitespace-nowrap">
                  {{ current + 1 }} von {{ focus.length }}
                </span>
              </p>
              <p class="mt-1 font-medium wrap-anywhere">{{ focus[current].text }}</p>
            </div>
            <table class="w-full">
              <thead class="max-lg:hidden">
                <tr class="border-b border-slate-200 text-left align-top text-sm">
                  <th scope="col" class="p-3 font-medium">Schüler</th>
                  <th
                    v-for="competency in focus"
                    :key="competency.id"
                    scope="col"
                    class="w-72 p-3 font-medium wrap-anywhere"
                  >
                    <span class="block text-xs font-normal text-slate-600">
                      {{ competency.number }} {{ competency.section_title }}
                    </span>
                    {{ competency.text }}
                  </th>
                </tr>
              </thead>
              <tbody>
                <tr
                  v-for="student in rating.students"
                  :key="student.id"
                  class="border-b border-slate-100 last:border-0"
                  data-testid="rating-row"
                >
                  <th scope="row" class="px-3 py-1 text-left font-medium wrap-anywhere">
                    <div class="lg:flex lg:items-center lg:justify-between lg:gap-3">
                      <span class="block">
                        {{ fullName(student) }}
                        <span v-if="severalClasses" class="text-sm font-normal text-slate-500">
                          {{ student.school_class_name }}
                        </span>
                      </span>
                      <button
                        type="button"
                        class="-ml-2 shrink-0 rounded-lg px-2 py-1 text-sm lg:ml-0"
                        :class="noteClass(student.id)"
                        :aria-label="`${noteLabel(student.id)}: ${fullName(student)}`"
                        @click="noteStudent = student"
                      >
                        {{ noteLabel(student.id) }}
                      </button>
                    </div>
                  </th>
                  <td
                    v-for="(competency, index) in focus"
                    :key="competency.id"
                    class="w-50 px-1 py-1 lg:w-72"
                    :class="{ 'max-lg:hidden': index !== current }"
                  >
                    <StarRating
                      :model-value="starsOf(competency.id, student.id)"
                      :label="`${fullName(student)}: ${competency.text}`"
                      @update:model-value="stars.set(keyOf(competency.id, student.id), $event)"
                    />
                  </td>
                </tr>
              </tbody>
            </table>
          </div>

          <!-- Stays above the status bar while the list scrolls. -->
          <div
            class="sticky bottom-8 -mx-4 mt-4 border-t border-slate-200 bg-slate-50 px-4 py-3"
          >
            <p v-if="error" class="mb-2 text-sm text-red-700" role="alert">{{ error }}</p>
            <p class="mb-2 text-sm text-slate-600" data-testid="deviations">
              {{ deviations ? countOf(deviations, 'Abweichung', 'Abweichungen') : 'Keine Abweichung' }}
              von 3 Sternen.
              <template v-if="unexplained">
                {{
                  countOf(
                    unexplained,
                    'Schüler mit Abweichung hat',
                    'Schüler mit Abweichung haben',
                  )
                }}
                noch keine Notiz.
              </template>
              <template v-if="dropped">
                Beim Speichern entfallen die Sterne der abgewählten Kompetenz.
              </template>
            </p>
            <div class="flex flex-wrap gap-2">
              <button
                v-if="current > 0"
                type="button"
                class="lg:hidden"
                :class="secondaryClass"
                @click="step(-1)"
              >
                Zurück
              </button>
              <button
                v-if="!isLast"
                type="button"
                class="grow lg:hidden"
                :class="primaryClass"
                @click="step(1)"
              >
                Nächste Kompetenz
              </button>
              <!-- On a phone only after the last competency (B7). -->
              <BusyButton
                class="max-lg:grow"
                :class="[primaryClass, { 'max-lg:hidden': !isLast }]"
                :busy="saving"
                @click="save"
              >
                Bewertung speichern
              </BusyButton>
              <button type="button" :class="secondaryClass" @click="choosing = true">
                Kompetenzen wählen
              </button>
              <button
                v-if="rating.rated"
                type="button"
                class="rounded-lg px-4 py-2 font-medium text-red-700 hover:bg-red-50 lg:ml-auto"
                @click="askRemove = true"
              >
                Bewertung entfernen
              </button>
            </div>
          </div>
        </template>
      </template>

      <BlockNotesDialog
        v-if="noteStudent"
        :block-id="store.blockId"
        :description="blockText"
        :student="noteStudent"
        @close="noteStudent = null"
      />

      <ConfirmDialog
        v-model:open="askRemove"
        title="Bewertung entfernen?"
        message="Alle Sterne dieses Blocks werden gelöscht. Nachweis und Notizen bleiben."
        confirm-label="Entfernen"
        :busy="removing"
        :error="removeError"
        @confirm="remove"
      />
    </template>
  </main>
</template>
