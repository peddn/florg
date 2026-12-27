import { defineStore } from 'pinia'

import { api } from '../api'

// The notes of one lesson block and the students they can be about.
export const useBlockNotesStore = defineStore('blockNotes', {
  state: () => ({
    blockId: null,
    // Both `null` until loaded.
    students: null,
    notes: null,
  }),
  actions: {
    async load(blockId) {
      if (blockId !== this.blockId) {
        this.blockId = blockId
        this.students = null
        this.notes = null
      }
      const result = await api('GET', `/lesson-blocks/${blockId}/notes`)
      const current = blockId === this.blockId
      if (result.ok && current) {
        this.students = result.data.students
        this.notes = result.data.notes
      }
      return { ...result, current }
    },
    // Changes answer once the list shows them.
    add(studentId, text) {
      const body = { student_id: studentId, text }
      return this.change(api('POST', `/lesson-blocks/${this.blockId}/notes`, body))
    },
    update(id, text) {
      return this.change(api('PUT', `/notes/${id}`, { text }))
    },
    remove(id) {
      return this.change(api('DELETE', `/notes/${id}`))
    },
    async change(request) {
      const result = await request
      return result.ok ? this.load(this.blockId) : result
    },
  },
})
