import { defineStore } from 'pinia'

import { api } from '../api'

// The timetables of one school year with their lessons.
export const useTimetablesStore = defineStore('timetables', {
  state: () => ({
    // Id of the school year the list belongs to.
    yearId: null,
    // Timetables by first day of validity. `null` until loaded.
    list: null,
    // Mondays of all school weeks, to choose week A from.
    schoolWeeks: [],
  }),
  actions: {
    async load(yearId) {
      if (yearId !== this.yearId) {
        this.yearId = yearId
        this.list = null
      }
      const result = await api('GET', `/school-years/${yearId}/timetables`)
      // Ignore an answer that arrives after another school year was chosen.
      if (result.ok && yearId === this.yearId) {
        this.list = result.data.timetables
        this.schoolWeeks = result.data.school_weeks
      }
      return result
    },
    // `input.copy_from_id` names a timetable whose lessons are taken over.
    create(input) {
      return this.changeAndReload(api('POST', `/school-years/${this.yearId}/timetables`, input))
    },
    update(id, input) {
      return this.changeAndReload(api('PUT', `/timetables/${id}`, input))
    },
    saveEntries(id, entries) {
      return this.changeAndReload(api('PUT', `/timetables/${id}/entries`, { entries }))
    },
    remove(id) {
      return this.changeAndReload(api('DELETE', `/timetables/${id}`))
    },
    // A change can move the end of another timetable, so all are loaded
    // again.
    async changeAndReload(request) {
      const result = await request
      if (result.ok) {
        await this.load(this.yearId)
      }
      return result
    },
  },
})
