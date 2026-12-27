<script setup>
// Chooses report types and saves their phrases as a file (concept, S14).
import { ref } from 'vue'

import { downloadJson, fileNamePart } from '../download'
import { countOf } from '../format'
import { usePhrasesStore } from '../stores/phrases'
import BusyButton from './BusyButton.vue'

const emit = defineEmits(['exported', 'cancel'])

const store = usePhrasesStore()

const chosen = ref(store.types.filter((type) => type.phrase_count).map((type) => type.id))
const busy = ref(false)
const error = ref(null)

async function save() {
  busy.value = true
  error.value = null
  const result = await store.exportTypes(chosen.value)
  busy.value = false
  if (!result.ok) {
    error.value = result.message
    return
  }
  const types = result.data.report_types
  const name = types.length === 1 ? `zeugnissaetze-${fileNamePart(types[0].name)}` : 'zeugnissaetze'
  downloadJson(`${name}.json`, result.data)
  emit('exported')
}
</script>

<template>
  <form class="grid gap-3" @submit.prevent="save">
    <ul class="divide-y divide-slate-200 rounded-lg border border-slate-200">
      <li v-for="type in store.types" :key="type.id">
        <label
          class="flex items-start gap-3 px-3 py-2"
          :class="type.phrase_count ? 'cursor-pointer hover:bg-slate-50' : 'text-slate-500'"
        >
          <input
            v-model="chosen"
            type="checkbox"
            :value="type.id"
            :disabled="busy || !type.phrase_count"
            class="mt-1 size-4 shrink-0 accent-teal-700"
          />
          <span class="min-w-0 grow wrap-anywhere">{{ type.name }}</span>
          <span class="text-sm whitespace-nowrap">
            {{ countOf(type.phrase_count, 'Satz', 'Sätze') }}
          </span>
        </label>
      </li>
    </ul>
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
        :disabled="chosen.length === 0"
      >
        Datei speichern
      </BusyButton>
    </div>
  </form>
</template>
