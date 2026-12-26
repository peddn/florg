<script setup>
// Chooses techniques (concept, J9). A missing one can be added to the list
// right here; it stays there even if the surrounding form is cancelled.
import { ref } from 'vue'

import { useTechniquesStore } from '../stores/masterData'
import BusyButton from './BusyButton.vue'

const store = useTechniquesStore()

// Ids of the chosen techniques.
const chosen = defineModel({ type: Array, required: true })

const name = ref('')
const busy = ref(false)
const error = ref(null)

async function add() {
  if (!name.value || busy.value) {
    return
  }
  error.value = null
  // Typing the name of an existing technique chooses it.
  const existing = store.list.find(
    (technique) => technique.name.toLowerCase() === name.value.toLowerCase(),
  )
  if (existing) {
    choose(existing.id)
    return
  }
  busy.value = true
  const result = await store.create({ name: name.value })
  busy.value = false
  if (result.ok) {
    choose(result.data.id)
  } else {
    error.value = result.message
  }
}

function choose(id) {
  chosen.value = [...new Set([...chosen.value, id])]
  name.value = ''
}
</script>

<template>
  <div class="grid gap-3">
    <p v-if="store.list.length === 0" class="text-sm text-slate-600">
      Es gibt noch keine Arbeitstechnik. Lege hier die erste an.
    </p>
    <ul v-else class="flex flex-wrap gap-2">
      <li v-for="technique in store.list" :key="technique.id" class="max-w-full">
        <label
          class="flex cursor-pointer items-center gap-2 rounded-lg border px-3 py-1.5"
          :class="
            chosen.includes(technique.id)
              ? 'border-teal-700 bg-teal-50 text-teal-900'
              : 'border-slate-300 hover:bg-slate-50'
          "
        >
          <input
            v-model="chosen"
            type="checkbox"
            :value="technique.id"
            class="size-4 shrink-0 accent-teal-700"
          />
          <span class="min-w-0 wrap-anywhere">{{ technique.name }}</span>
        </label>
      </li>
    </ul>
    <div class="flex flex-wrap items-end gap-2">
      <label class="block text-sm font-medium text-slate-700">
        Fehlt eine?
        <!-- Enter adds the technique instead of sending the form around it. -->
        <input
          v-model.trim="name"
          type="text"
          maxlength="100"
          placeholder="z. B. Hobeln"
          class="mt-1 block w-56 rounded-lg border border-slate-300 px-3 py-2 text-base"
          @keydown.enter.prevent="add"
        />
      </label>
      <BusyButton
        class="rounded-lg border border-slate-300 px-4 py-2 font-medium hover:bg-slate-100"
        :busy="busy"
        :disabled="!name"
        @click="add"
      >
        Hinzufügen
      </BusyButton>
    </div>
    <p v-if="error" class="text-sm text-red-700" role="alert">{{ error }}</p>
  </div>
</template>
