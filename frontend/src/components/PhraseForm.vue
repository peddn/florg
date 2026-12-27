<script setup>
// The five phrases of a section, with a preview of the one being written
// (concept, S7a).
import { onBeforeUnmount, reactive, ref, watch } from 'vue'

import { LEVEL_LABELS, addressLabel } from '../format'
import { usePhrasesStore } from '../stores/phrases'
import BusyButton from './BusyButton.vue'

const props = defineProps({
  // { id, number, title, texts }
  section: { type: Object, required: true },
  busy: { type: Boolean, default: false },
  error: { type: String, default: null },
})
const emit = defineEmits(['submit', 'cancel'])

const PREVIEW_DELAY = 250

const store = usePhrasesStore()
const texts = reactive(props.section.texts.map((text) => text ?? ''))
// Index of the phrase shown in the preview: the one focused last. The window
// starts with the focus on the first.
const current = ref(0)
// { lines: [{ form_of_address, first, later }], error }, or null.
const preview = ref(null)
const previewError = ref(null)

let timer = null

async function loadPreview() {
  const text = texts[current.value]
  if (!text.trim()) {
    preview.value = null
    previewError.value = null
    return
  }
  const result = await store.preview(text)
  // Something else may have been typed meanwhile.
  if (text === texts[current.value]) {
    preview.value = result.data?.lines ? result.data : null
    previewError.value = result.message
  }
}

// Waits for a pause in typing.
watch(
  () => [current.value, texts[current.value]],
  () => {
    clearTimeout(timer)
    timer = setTimeout(loadPreview, PREVIEW_DELAY)
  },
)
loadPreview()
onBeforeUnmount(() => clearTimeout(timer))
</script>

<template>
  <form class="grid gap-4" @submit.prevent="emit('submit', [...texts])">
    <div class="rounded-lg bg-slate-50 p-3 text-sm text-slate-700">
      <p>
        <code class="font-semibold">{Name}</code> wird beim ersten Mal zum Vornamen, danach zu „er“
        oder „sie“.
      </p>
      <p class="mt-1">
        <code class="font-semibold">{seinen/ihren}</code> nennt die Form für „er“ und für „sie“. Eine
        dritte gilt für „nur Vorname“, z. B.
        <code class="font-semibold">{seinen/ihren/den}</code>.
      </p>
    </div>

    <div class="grid gap-4 md:grid-cols-[3fr_2fr]">
      <div class="grid min-w-0 gap-3">
        <label
          v-for="(label, index) in LEVEL_LABELS"
          :key="index"
          class="block text-sm font-medium text-slate-700"
        >
          {{ label }}
          <textarea
            v-model="texts[index]"
            rows="2"
            maxlength="500"
            class="mt-1 block w-full rounded-lg border px-3 py-2 text-base font-normal"
            :class="index === current ? 'border-teal-600' : 'border-slate-300'"
            @focus="current = index"
          />
        </label>
      </div>

      <section
        class="min-w-0 self-start rounded-lg border border-slate-200 p-3 md:sticky md:top-0"
        aria-label="Vorschau"
        aria-live="polite"
        data-testid="phrase-preview"
      >
        <h3 class="text-sm font-semibold">Vorschau: {{ LEVEL_LABELS[current] }}</h3>
        <p v-if="previewError || preview?.error" class="mt-2 text-sm text-red-700">
          {{ previewError ?? preview.error }}
        </p>
        <p v-else-if="!preview" class="mt-2 text-sm text-slate-600">Noch kein Satz.</p>
        <dl v-else class="mt-2 grid gap-2 text-sm">
          <div v-for="line in preview.lines" :key="line.form_of_address">
            <dt class="text-slate-500">{{ addressLabel(line.form_of_address) }}</dt>
            <dd>{{ line.first }}</dd>
            <dd v-if="line.later !== line.first" class="text-slate-600">
              später: {{ line.later }}
            </dd>
          </div>
        </dl>
      </section>
    </div>

    <p v-if="error" class="text-sm text-red-700" role="alert">{{ error }}</p>
    <div class="flex justify-end gap-2">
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
      >
        Speichern
      </BusyButton>
    </div>
  </form>
</template>
