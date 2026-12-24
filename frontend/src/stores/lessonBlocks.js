import { defineStore } from 'pinia'

import { api } from '../api'

// The lesson blocks of one learning group.
export const useLessonBlocksStore = defineStore('lessonBlocks', {
  state: () => ({
    groupId: null,
    // Blocks in order. `null` until loaded.
    list: null,
    // Lessons of all blocks that are not cancelled.
    budget: 0,
  }),
  actions: {
    // Always starts empty: timetables and free days change the blocks on
    // other pages.
    async load(groupId) {
      this.groupId = groupId
      this.list = null
      const result = await api('GET', `/learning-groups/${groupId}/lesson-blocks`)
      // Ignore an answer that arrives after another group was opened.
      if (result.ok && groupId === this.groupId) {
        this.list = result.data.blocks
        this.budget = result.data.lesson_budget
      }
      return result
    },
  },
})
