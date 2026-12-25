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
        this.show(result.data)
      }
      return result
    },
    show(data) {
      this.list = data.blocks
      this.budget = data.lesson_budget
    },
    // All changes answer with the new list of the learning group.
    create(input) {
      return this.change(`/learning-groups/${this.groupId}/lesson-blocks`, input)
    },
    split(id, firstDuration) {
      return this.change(`/lesson-blocks/${id}/split`, { first_duration: firstDuration })
    },
    cancel(id, reason) {
      return this.change(`/lesson-blocks/${id}/cancel`, { reason: reason || null })
    },
    restore(id) {
      return this.change(`/lesson-blocks/${id}/restore`)
    },
    // Sets a day of the learning group back to the timetable.
    resetDay(date) {
      return this.change(`/learning-groups/${this.groupId}/lesson-blocks/reset`, { date })
    },
    async change(path, body) {
      const groupId = this.groupId
      const result = await api('POST', path, body)
      if (result.ok && groupId === this.groupId) {
        this.show(result.data)
      }
      return result
    },
  },
})
