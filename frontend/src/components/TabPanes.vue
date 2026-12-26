<script setup>
// Tabs within a window or page, one slot per tab. Behaviour (arrow keys,
// screen readers) comes from Reka UI. Pages use this component instead of
// Reka UI directly.
import { TabsContent, TabsList, TabsRoot, TabsTrigger } from 'reka-ui'

defineProps({
  // [{ value, label }]. The slot of a tab has the name `value`.
  tabs: { type: Array, required: true },
  // Names the group of tabs for screen readers.
  label: { type: String, required: true },
})

// The open tab.
const open = defineModel({ type: String, required: true })
</script>

<template>
  <TabsRoot v-model="open">
    <TabsList class="flex gap-1 overflow-x-auto border-b border-slate-200" :aria-label="label">
      <TabsTrigger
        v-for="tab in tabs"
        :key="tab.value"
        :value="tab.value"
        class="border-b-2 border-transparent px-3 py-2 font-medium whitespace-nowrap text-slate-600 hover:text-slate-900 data-[state=active]:border-teal-700 data-[state=active]:text-teal-800"
      >
        {{ tab.label }}
      </TabsTrigger>
    </TabsList>
    <!-- All panes lie on top of each other, so entries stay and the size
         does not change with the tab. -->
    <div class="mt-3 grid grid-cols-1">
      <TabsContent
        v-for="tab in tabs"
        :key="tab.value"
        :value="tab.value"
        force-mount
        class="col-start-1 row-start-1 min-w-0 data-[state=inactive]:invisible"
      >
        <slot :name="tab.value" />
      </TabsContent>
    </div>
  </TabsRoot>
</template>
