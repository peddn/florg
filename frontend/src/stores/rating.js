import { defineStore } from 'pinia'

import { api } from '../api'

// The rating of one lesson block.
export const useRatingStore = defineStore('rating', {
  state: () => ({
    blockId: null,
    // The rating as the backend answers it. `null` until loaded.
    rating: null,
  }),
  actions: {
    // Always starts fresh: the record or the students may have changed.
    async load(blockId) {
      this.blockId = blockId
      this.rating = null
      const result = await api('GET', `/lesson-blocks/${blockId}/rating`)
      const current = blockId === this.blockId
      if (result.ok && current) {
        this.rating = result.data
      }
      return { ...result, current }
    },
    save(observations) {
      return api('PUT', `/lesson-blocks/${this.blockId}/rating`, { observations })
    },
    remove() {
      return api('DELETE', `/lesson-blocks/${this.blockId}/rating`)
    },
  },
})
