// Copies text to the clipboard and tells how it went.

import { ref } from 'vue'

export function useCopy() {
  // What happened to the last attempt, { ok, text }, or null.
  const copied = ref(null)

  async function copy(text) {
    try {
      await navigator.clipboard.writeText(text)
      copied.value = { ok: true, text: 'Kopiert.' }
    } catch {
      copied.value = { ok: false, text: 'Der Browser hat das Kopieren nicht erlaubt.' }
    }
  }

  return { copied, copy }
}
