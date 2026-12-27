<script setup>
// Copies or prints the document of a page. Printing also saves as PDF.
import { useCopy } from '../clipboard'

defineProps({
  // Returns the document as text.
  text: { type: Function, required: true },
  // Until the document is loaded.
  disabled: { type: Boolean, default: false },
})

const { copied, copy } = useCopy()

function print() {
  window.print()
}
</script>

<template>
  <div class="flex flex-wrap items-center gap-2">
    <button
      type="button"
      class="rounded-lg border border-slate-300 bg-white px-4 py-2 font-medium hover:bg-slate-100 disabled:opacity-60"
      :disabled="disabled"
      @click="copy(text())"
    >
      Kopieren
    </button>
    <button
      type="button"
      class="rounded-lg bg-teal-700 px-4 py-2 font-medium text-white hover:bg-teal-800 disabled:opacity-60"
      :disabled="disabled"
      @click="print"
    >
      Drucken
    </button>
    <span
      v-if="copied"
      class="text-sm font-medium"
      :class="copied.ok ? 'text-teal-800' : 'text-red-700'"
      role="status"
    >
      {{ copied.text }}
    </span>
  </div>
</template>
