<script setup>
// What can be done with one lesson block: cancel it, take that back, split
// it, or set its day back to the timetable.
import { computed, ref } from 'vue'

import { hintText } from '../format'
import BusyButton from './BusyButton.vue'

const props = defineProps({
  block: { type: Object, required: true },
  yearId: { type: [String, Number], required: true },
  // Whether the day differs from the timetable.
  canReset: { type: Boolean, default: false },
  busy: { type: Boolean, default: false },
  error: { type: String, default: null },
})
const emit = defineEmits(['split', 'cancel-block', 'restore', 'reset'])

const reason = ref(props.block.cancel_reason ?? '')
const firstDuration = ref(1)
// The action whose request is running. Only its button is locked.
const running = ref(null)

function start(action, ...values) {
  running.value = action
  emit(action, ...values)
}

// Lessons after which the block can be split.
const splitChoices = computed(() =>
  Array.from({ length: props.block.duration - 1 }, (_, i) => ({
    duration: i + 1,
    period: props.block.first_period + i,
  })),
)

const secondaryClass =
  'rounded-lg border border-slate-300 px-4 py-2 font-medium whitespace-nowrap hover:bg-slate-100'
const fieldClass =
  'mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-base'
</script>

<template>
  <div class="grid gap-5">
    <p
      v-for="hint in block.hints"
      :key="hint"
      class="rounded-lg bg-amber-50 px-3 py-2 text-sm text-amber-900"
    >
      {{ hintText(hint) }}
    </p>
    <p v-if="block.held" class="text-slate-700">
      Zu diesem Block gibt es einen Nachweis. Teilen oder als Ausfall markieren lässt er sich erst,
      wenn du den Nachweis in der
      <RouterLink
        :to="{ name: 'week', params: { yearId, date: block.date }, hash: `#block-${block.id}` }"
        class="text-teal-800 underline"
        >Wochenansicht</RouterLink
      >
      entfernst.
    </p>

    <form
      v-if="!block.held"
      class="flex flex-wrap items-end gap-2"
      @submit.prevent="start('cancel-block', reason)"
    >
      <label class="block min-w-48 flex-1 text-sm font-medium text-slate-700">
        Grund für den Ausfall <span class="font-normal text-slate-500">(optional)</span>
        <input
          v-model.trim="reason"
          type="text"
          maxlength="100"
          placeholder="z. B. Wandertag"
          :class="fieldClass"
        />
      </label>
      <BusyButton
        type="submit"
        :class="secondaryClass"
        :busy="busy && running === 'cancel-block'"
      >
        {{ block.status === 'cancelled' ? 'Grund speichern' : 'Als Ausfall markieren' }}
      </BusyButton>
    </form>

    <form
      v-if="block.status === 'planned' && !block.held && block.duration > 1"
      class="flex flex-wrap items-end gap-2"
      @submit.prevent="start('split', firstDuration)"
    >
      <label class="block min-w-48 flex-1 text-sm font-medium text-slate-700">
        In zwei Blöcke teilen
        <select v-model="firstDuration" :class="fieldClass">
          <option v-for="choice in splitChoices" :key="choice.duration" :value="choice.duration">
            nach der {{ choice.period }}. Stunde
          </option>
        </select>
      </label>
      <BusyButton type="submit" :class="secondaryClass" :busy="busy && running === 'split'">
        Teilen
      </BusyButton>
    </form>

    <div v-if="block.status === 'cancelled' || canReset" class="flex flex-wrap gap-2">
      <BusyButton
        v-if="block.status === 'cancelled'"
        :class="secondaryClass"
        :busy="busy && running === 'restore'"
        @click="start('restore')"
      >
        Ausfall zurücknehmen
      </BusyButton>
      <button v-if="canReset" type="button" :class="secondaryClass" @click="emit('reset')">
        Tag zurücksetzen
      </button>
    </div>

    <p v-if="error" class="text-sm text-red-700" role="alert">{{ error }}</p>
  </div>
</template>
