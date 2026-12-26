import { defineStore } from 'pinia'

import { api } from '../api'
import { today } from '../format'

// One week of all learning groups of a school year.
export const useWeekStore = defineStore('week', {
  state: () => ({
    yearId: null,
    // The week as the backend answers it. `null` until loaded.
    week: null,
    // Counts the requests, to ignore answers that arrive too late.
    request: 0,
  }),
  actions: {
    // Loads the week of `date`. Without a date it is the week of today, or
    // of the next school day if there are no lessons today. The week shown
    // before stays until the new one has arrived.
    async load(yearId, date) {
      if (yearId !== this.yearId) {
        this.yearId = yearId
        this.week = null
      }
      this.request += 1
      const request = this.request
      const query = date ? `day=${date}` : `day=${today()}&next_school_day=true`
      const result = await api('GET', `/school-years/${yearId}/week?${query}`)
      const current = request === this.request
      if (result.ok && current) {
        this.week = result.data
      }
      return { ...result, current }
    },
  },
})
