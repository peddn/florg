import { defineStore } from 'pinia'

import { api } from '../api'

// Everything stored about one student.
export const useStudentOverviewStore = defineStore('studentOverview', {
  state: () => ({
    studentId: null,
    // The overview as the backend answers it. `null` until loaded.
    overview: null,
  }),
  actions: {
    // Always starts fresh: records and ratings may have changed.
    load(studentId) {
      this.studentId = studentId
      this.overview = null
      return this.fetch(studentId)
    },
    async fetch(studentId) {
      const result = await api('GET', `/students/${studentId}/overview`)
      const current = studentId === this.studentId
      if (result.ok && current) {
        this.overview = result.data
      }
      return { ...result, current }
    },
    // Changes of notes answer once the overview shows them.
    addNote(input) {
      return this.change(api('POST', `/students/${this.studentId}/notes`, input))
    },
    updateNote(id, input) {
      return this.change(api('PUT', `/notes/${id}`, input))
    },
    removeNote(id) {
      return this.change(api('DELETE', `/notes/${id}`))
    },
    async change(request) {
      const result = await request
      return result.ok ? this.fetch(this.studentId) : result
    },
  },
})
