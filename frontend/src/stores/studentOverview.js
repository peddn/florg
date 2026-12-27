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
    async load(studentId) {
      this.studentId = studentId
      this.overview = null
      const result = await api('GET', `/students/${studentId}/overview`)
      const current = studentId === this.studentId
      if (result.ok && current) {
        this.overview = result.data
      }
      return { ...result, current }
    },
  },
})
