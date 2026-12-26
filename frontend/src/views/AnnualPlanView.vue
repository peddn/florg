<script setup>
// The annual plan of a learning group: its learning units in order, and
// planned against available lessons, and the computed dates (concept, J1 to
// J6).
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import BusyButton from '../components/BusyButton.vue'
import CompetencyList from '../components/CompetencyList.vue'
import ConfirmDialog from '../components/ConfirmDialog.vue'
import LearningUnitCopy from '../components/LearningUnitCopy.vue'
import LearningUnitExport from '../components/LearningUnitExport.vue'
import LearningUnitForm from '../components/LearningUnitForm.vue'
import LearningUnitImport from '../components/LearningUnitImport.vue'
import ModalDialog from '../components/ModalDialog.vue'
import { countOf, formatDayMonthRange, unitHint, unitKindLabel } from '../format'
import { useAnnualPlanStore } from '../stores/annualPlan'
import { useCatalogsStore } from '../stores/catalogs'
import { useLearningGroupsStore } from '../stores/learningGroups'
import { useTechniquesStore, useTopicAreasStore } from '../stores/masterData'

const store = useAnnualPlanStore()
const groups = useLearningGroupsStore()
const topicAreas = useTopicAreasStore()
const catalogs = useCatalogsStore()
const techniques = useTechniquesStore()
const route = useRoute()
const router = useRouter()

const group = computed(() => groups.current)
const plan = computed(() => store.plan)
const loadError = ref(null)
const busy = ref(false)
const error = ref(null)
// The open window, or null: { type, unit } with the types 'edit', 'copy',
// 'export', 'import', 'delete' and 'competencies'. `unit` is null while a new one is created.
const dialog = ref(null)
// The move that is on its way: { id, direction }, or null.
const moving = ref(null)
const moveError = ref(null)

watch(
  () => route.params.groupId,
  async (groupId) => {
    if (!groupId) {
      return
    }
    dialog.value = null
    moveError.value = null
    const [result, units, areas, trees, all] = await Promise.all([
      groups.loadCurrent(groupId),
      store.load(Number(groupId)),
      topicAreas.load(),
      catalogs.loadTrees(),
      techniques.load(),
    ])
    loadError.value =
      result.message ?? units.message ?? areas.message ?? trees.message ?? all.message
    // An address that names the wrong school year is corrected.
    if (result.ok && String(result.data.school_year_id) !== String(route.params.yearId)) {
      await router.replace({
        name: 'annualPlan',
        params: { yearId: result.data.school_year_id, groupId },
      })
    }
  },
  { immediate: true },
)

// Lessons that are still free. Negative if too many are planned.
const free = computed(() => plan.value.lesson_budget - plan.value.planned_lessons)
const share = computed(() => {
  const { lesson_budget: budget, planned_lessons: planned } = plan.value
  return budget > 0 ? Math.min(100, (planned / budget) * 100) : planned > 0 ? 100 : 0
})

// Names of the techniques of a learning unit in display order.
function techniqueNames(unit) {
  return techniques.list
    .filter((technique) => unit.technique_ids.includes(technique.id))
    .map((technique) => technique.name)
    .join(', ')
}

function show(type, unit = null) {
  error.value = null
  dialog.value = { type, unit }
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

function save(input) {
  const unit = dialog.value.unit
  return run(unit ? store.update(unit.id, input) : store.create(input))
}

function copy(unitIds) {
  return run(store.copy(unitIds))
}

function remove() {
  return run(store.remove(dialog.value.unit.id))
}

async function move(unit, direction) {
  moving.value = { id: unit.id, direction }
  moveError.value = null
  const result = await store.move(unit.id, direction)
  moving.value = null
  moveError.value = result.message
}

function isMoving(unit, direction) {
  return moving.value?.id === unit.id && moving.value.direction === direction
}
</script>

<template>
  <main class="mx-auto max-w-6xl p-4">
    <RouterLink
      :to="{ name: 'learningGroup', params: route.params }"
      class="text-sm text-teal-800 underline"
    >
      Zur Lerngruppe
    </RouterLink>

    <p v-if="loadError" class="mt-4 text-red-700" role="alert">{{ loadError }}</p>
    <p
      v-else-if="
        !group ||
        !plan ||
        topicAreas.list === null ||
        catalogs.trees === null ||
        techniques.list === null
      "
      class="mt-4 text-slate-500"
    >
      Wird geladen …
    </p>

    <template v-else>
      <div class="mt-3 flex flex-wrap items-center justify-between gap-3">
        <h1 class="text-2xl font-semibold">Jahresplan {{ group.name }}</h1>
        <div class="flex flex-wrap gap-2">
          <button
            type="button"
            class="rounded-lg border border-slate-300 bg-white px-4 py-2 font-medium hover:bg-slate-100"
            @click="show('copy')"
          >
            Übernehmen
          </button>
          <button
            type="button"
            class="rounded-lg border border-slate-300 bg-white px-4 py-2 font-medium hover:bg-slate-100 disabled:opacity-60"
            :disabled="plan.units.length === 0"
            @click="show('export')"
          >
            Exportieren
          </button>
          <button
            type="button"
            class="rounded-lg border border-slate-300 bg-white px-4 py-2 font-medium hover:bg-slate-100"
            @click="show('import')"
          >
            Importieren
          </button>
          <button
            type="button"
            class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800"
            @click="show('edit')"
          >
            Lerneinheit anlegen
          </button>
        </div>
      </div>

      <section class="mt-4 rounded-xl border border-slate-200 bg-white p-4 shadow-sm">
        <p data-testid="plan-balance">
          <span class="font-semibold">{{ plan.planned_lessons }} von {{ plan.lesson_budget }} Stunden</span>
          verplant<template v-if="free > 0">, {{ free }} noch frei</template>
        </p>
        <div class="mt-2 h-2 overflow-hidden rounded-full bg-slate-200" aria-hidden="true">
          <div
            class="h-full rounded-full"
            :class="free < 0 ? 'bg-amber-500' : 'bg-teal-600'"
            :style="{ width: `${share}%` }"
          />
        </div>
        <p v-if="free < 0" class="mt-2 text-sm font-medium text-amber-800" role="status">
          {{ countOf(-free, 'Stunde', 'Stunden') }} zu viel verplant.
        </p>
        <p v-if="plan.lesson_budget === 0" class="mt-2 text-sm text-slate-600">
          Verfügbare Stunden entstehen, sobald die Lerngruppe im
          <RouterLink
            :to="{ name: 'timetable', params: { yearId: route.params.yearId } }"
            class="text-teal-800 underline"
            >Stundenplan</RouterLink
          >
          steht.
        </p>
      </section>

      <p v-if="moveError" class="mt-4 text-red-700" role="alert">{{ moveError }}</p>
      <p v-if="plan.units.length === 0" class="mt-4 text-slate-600">
        Es gibt noch keine Lerneinheiten.
      </p>
      <ol
        v-else
        class="mt-4 divide-y divide-slate-200 rounded-xl border border-slate-200 bg-white shadow-sm"
      >
        <li
          v-for="(unit, index) in plan.units"
          :key="unit.id"
          class="flex flex-wrap items-start gap-x-4 gap-y-2 px-4 py-3"
          data-testid="learning-unit"
        >
          <span class="w-6 pt-0.5 text-right text-slate-500 tabular-nums">{{ index + 1 }}.</span>
          <div class="min-w-0 flex-1">
            <p class="font-medium">{{ unit.name }}</p>
            <p class="text-sm text-slate-600">
              {{ unit.topic_area_name }} · {{ unitKindLabel(unit.kind) }}
            </p>
            <p v-if="unit.block_count > 0" class="text-sm" data-testid="unit-dates">
              {{ formatDayMonthRange(unit.first_date, unit.last_date) }} ·
              {{ countOf(unit.block_count, 'Block', 'Blöcke') }}
            </p>
            <p
              v-if="plan.lesson_budget > 0 && unitHint(unit)"
              class="text-sm font-medium text-amber-800"
            >
              Hinweis: {{ unitHint(unit) }}
            </p>
            <p v-if="unit.description" class="mt-1 text-sm break-words whitespace-pre-line text-slate-500">
              {{ unit.description }}
            </p>
            <p v-if="unit.technique_ids.length > 0" class="mt-1 text-sm" data-testid="techniques">
              {{ techniqueNames(unit) }}
            </p>
            <button
              v-if="unit.competency_ids.length > 0"
              type="button"
              class="mt-1 text-sm text-teal-800 underline"
              :aria-label="`${countOf(unit.competency_ids.length, 'Kompetenz', 'Kompetenzen')} von ${unit.name} zeigen`"
              @click="show('competencies', unit)"
            >
              {{ countOf(unit.competency_ids.length, 'Kompetenz', 'Kompetenzen') }}
            </button>
            <p v-else class="mt-1 text-sm text-slate-500">Keine Kompetenzen</p>
          </div>
          <span class="pt-0.5 font-medium whitespace-nowrap tabular-nums">
            {{ countOf(unit.lesson_quota, 'Stunde', 'Stunden') }}
          </span>
          <div class="flex w-full justify-end gap-1 sm:w-auto">
            <BusyButton
              class="rounded-lg border border-slate-300 px-2.5 py-1 text-sm hover:bg-slate-100"
              :aria-label="`${unit.name} nach oben`"
              title="Nach oben"
              :busy="isMoving(unit, 'up')"
              :disabled="index === 0"
              @click="move(unit, 'up')"
            >
              ↑
            </BusyButton>
            <BusyButton
              class="rounded-lg border border-slate-300 px-2.5 py-1 text-sm hover:bg-slate-100"
              :aria-label="`${unit.name} nach unten`"
              title="Nach unten"
              :busy="isMoving(unit, 'down')"
              :disabled="index === plan.units.length - 1"
              @click="move(unit, 'down')"
            >
              ↓
            </BusyButton>
            <button
              type="button"
              class="rounded-lg px-2 py-1 text-sm font-medium text-teal-800 hover:bg-teal-50"
              :aria-label="`${unit.name} ändern`"
              @click="show('edit', unit)"
            >
              Ändern
            </button>
            <button
              type="button"
              class="rounded-lg px-2 py-1 text-sm font-medium text-red-700 hover:bg-red-50"
              :aria-label="`${unit.name} löschen`"
              @click="show('delete', unit)"
            >
              Löschen
            </button>
          </div>
        </li>
      </ol>

      <ModalDialog
        :open="dialog?.type === 'edit'"
        :title="dialog?.unit ? 'Lerneinheit ändern' : 'Neue Lerneinheit'"
        wide
        keep-open
        @update:open="setOpen"
      >
        <LearningUnitForm
          :unit="dialog?.unit"
          :topic-areas="topicAreas.list"
          :catalogs="catalogs.trees"
          :busy="busy"
          :error="error"
          @submit="save"
          @cancel="setOpen(false)"
        />
      </ModalDialog>

      <ModalDialog
        :open="dialog?.type === 'competencies'"
        :title="`Kompetenzen von „${dialog?.unit?.name}“`"
        wide
        @update:open="setOpen"
      >
        <CompetencyList :catalogs="catalogs.trees" :ids="dialog?.unit?.competency_ids ?? []" />
        <div class="mt-4 flex justify-end">
          <button
            type="button"
            class="rounded-lg px-4 py-2 font-medium text-slate-600 hover:bg-slate-100"
            @click="setOpen(false)"
          >
            Schließen
          </button>
        </div>
      </ModalDialog>

      <ModalDialog
        :open="dialog?.type === 'copy'"
        title="Lerneinheiten übernehmen"
        description="Die Kopien stehen am Ende des Jahresplans. Das Original bleibt, wie es ist."
        keep-open
        @update:open="setOpen"
      >
        <LearningUnitCopy
          :year-id="group.school_year_id"
          :busy="busy"
          :error="error"
          @submit="copy"
          @cancel="setOpen(false)"
        />
      </ModalDialog>

      <ModalDialog
        :open="dialog?.type === 'export'"
        title="Lerneinheiten exportieren"
        description="Die Datei enthält auch Arbeitstechniken und Kompetenzen, aber keine Schülerdaten."
        keep-open
        @update:open="setOpen"
      >
        <LearningUnitExport @exported="setOpen(false)" @cancel="setOpen(false)" />
      </ModalDialog>

      <ModalDialog
        :open="dialog?.type === 'import'"
        title="Lerneinheiten importieren"
        description="Die Lerneinheiten stehen danach am Ende des Jahresplans."
        keep-open
        @update:open="setOpen"
      >
        <LearningUnitImport @imported="setOpen(false)" @cancel="setOpen(false)" />
      </ModalDialog>

      <ConfirmDialog
        :open="dialog?.type === 'delete'"
        title="Lerneinheit löschen?"
        :message="`„${dialog?.unit?.name}“ wird aus dem Jahresplan gelöscht.`"
        :busy="busy"
        :error="error"
        @confirm="remove"
        @update:open="setOpen"
      />
    </template>
  </main>
</template>
