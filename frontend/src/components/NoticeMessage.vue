<script setup>
// A short message about what a change did, until it is closed.
const message = defineModel({ type: String, default: null })
</script>

<template>
  <!-- The element stays, so screen readers announce a new message. -->
  <div role="status">
    <p
      v-if="message"
      class="my-4 flex items-center justify-between gap-3 rounded-lg border border-teal-200 bg-teal-50 px-4 py-2 text-sm text-teal-900"
    >
      {{ message }}
      <button
        type="button"
        class="rounded-lg px-2 py-1 font-medium hover:bg-teal-100"
        @click="message = null"
      >
        Schließen
      </button>
    </p>
  </div>
</template>
