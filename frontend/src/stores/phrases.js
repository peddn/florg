import { defineStore } from 'pinia'

import { api } from '../api'

// Report types and their phrases.
export const usePhrasesStore = defineStore('phrases', {
  state: () => ({
    // [{ id, name, period, sentence_count, min_observations, phrase_count }].
    // `null` until loaded.
    types: null,
    // Id of the report type whose phrases are shown.
    typeId: null,
    // Its phrases: [{ id, title, version, sections: [{ id, number, title,
    // texts }] }]. `texts` has one place per level, null without a phrase.
    // `null` until loaded.
    catalogs: null,
  }),
  getters: {
    type: (state) => state.types?.find((type) => type.id === state.typeId) ?? null,
  },
  actions: {
    // Loads everything. The report type shown last stays, else the first.
    async load() {
      const result = await this.loadTypes()
      return result.ok && this.typeId !== null ? this.loadPhrases() : result
    },
    async loadTypes() {
      const result = await api('GET', '/report-types')
      if (result.ok) {
        this.types = result.data
        if (!this.type) {
          this.typeId = this.types[0]?.id ?? null
          this.catalogs = null
        }
      }
      return result
    },
    async loadPhrases() {
      const id = this.typeId
      const result = await api('GET', `/report-types/${id}/phrases`)
      // Another report type may have been chosen meanwhile.
      if (result.ok && id === this.typeId) {
        this.catalogs = result.data
      }
      return result
    },
    choose(id) {
      this.typeId = id
      this.catalogs = null
      return this.loadPhrases()
    },
    // A new report type is shown right away.
    async createType(input) {
      const result = await api('POST', '/report-types', input)
      if (result.ok) {
        this.typeId = result.data.id
        this.catalogs = null
        await this.load()
      }
      return result
    },
    async updateType(id, input) {
      const result = await api('PUT', `/report-types/${id}`, input)
      if (result.ok) {
        await this.loadTypes()
      }
      return result
    },
    async removeType(id) {
      const result = await api('DELETE', `/report-types/${id}`)
      if (result.ok) {
        await this.load()
      }
      return result
    },
    // Saves the five phrases of a section.
    async save(section, texts) {
      const result = await api(
        'PUT',
        `/report-types/${this.typeId}/sections/${section.id}/phrases`,
        { texts },
      )
      if (result.ok) {
        section.texts = result.data
        await this.loadTypes()
      }
      return result
    },
    // How a phrase reads for each form of address.
    preview(text) {
      return api('GET', `/phrases/preview?text=${encodeURIComponent(text)}`)
    },
  },
})
