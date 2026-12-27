<script setup>
// Takes over the phrases of another report type (concept, S5).
import { computed, ref } from 'vue'

import { countOf } from '../format'
import { usePhrasesStore } from '../stores/phrases'
import BusyButton from './BusyButton.vue'

defineProps({
  busy: { type: Boolean, default: false },
  error: { type: String, default: null },
})
const emit = defineEmits(['submit', 'cancel'])

const store = usePhrasesStore()

const sources = computed(() =>
  store.types.filter((type) => type.id !== store.typeId && type.phrase_count),
)
const fromId = ref(sources.value[0]?.id ?? null)
</script>

<template>
  <form class="grid gap-3" @submit.prevent="emit('submit', fromId)">
    <p v-if="!sources.length" class="text-slate-600">
      Keine andere Zeugnisart hat Sätze, die du kopieren könntest.
    </p>
    <template v-else>
      <label class="block text-sm font-medium text-slate-700">
        Sätze kopieren aus
        <select
          v-model="fromId"
          class="mt-1 block w-full rounded-lg border border-slate-300 bg-white px-3 py-2 text-base text-slate-900"
        >
          <option v-for="type in sources" :key="type.id" :value="type.id">
            {{ type.name }} ({{ countOf(type.phrase_count, 'Satz', 'Sätze') }})
          </option>
        </select>
      </label>
      <p class="text-sm text-slate-600">
        Gefüllt werden nur leere Stellen. Sätze, die „{{ store.type?.name }}“ schon hat, bleiben.
      </p>
    </template>
    <p v-if="error" class="text-sm text-red-700" role="alert">{{ error }}</p>
    <div class="mt-2 flex justify-end gap-2">
      <button
        type="button"
        class="rounded-lg px-4 py-2 font-medium text-slate-600 hover:bg-slate-100"
        @click="emit('cancel')"
      >
        Abbrechen
      </button>
      <BusyButton
        type="submit"
        class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800"
        :busy="busy"
        :disabled="fromId === null"
      >
        Kopieren
      </BusyButton>
    </div>
  </form>
</template>
