import { defineStore } from 'pinia'

import { api } from '../api'

// The records of one learning group in a period.
export const useRecordListStore = defineStore('recordList', {
  state: () => ({
    groupId: null,
    // The list as the backend answers it. `null` until loaded.
    list: null,
    // Counts the requests, to ignore answers that arrive too late.
    request: 0,
  }),
  actions: {
    // Without `from` the list starts with the school year, without `to` it
    // ends today. The list shown before stays until the new one arrives.
    async load(groupId, from, to) {
      if (groupId !== this.groupId) {
        this.groupId = groupId
        this.list = null
      }
      this.request += 1
      const request = this.request
      const query = new URLSearchParams()
      if (from) {
        query.set('from', from)
      }
      if (to) {
        query.set('to', to)
      }
      const result = await api('GET', `/learning-groups/${groupId}/record-list?${query}`)
      const current = request === this.request
      if (result.ok && current) {
        this.list = result.data
      }
      return { ...result, current }
    },
  },
})
