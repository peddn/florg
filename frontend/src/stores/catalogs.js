import { defineStore } from 'pinia'

import { api } from '../api'

// Catalogs of competencies. They are imported from a file and never
// changed afterwards.
export const useCatalogsStore = defineStore('catalogs', {
  state: () => ({
    // All catalogs without their trees. `null` until loaded.
    list: null,
    // All catalogs with their trees, to choose competencies from. `null`
    // until loaded.
    trees: null,
    // The open catalog with its tree, or null.
    current: null,
    // Curricula that come with florg: [{ title, version, imported, json }].
    // `null` until loaded.
    included: null,
  }),
  actions: {
    async load() {
      const result = await api('GET', '/catalogs')
      if (result.ok) {
        this.list = result.data
      }
      return result
    },
    async loadIncluded() {
      const result = await api('GET', '/catalogs/included')
      if (result.ok) {
        this.included = result.data
      }
      return result
    },
    async loadTrees() {
      const result = await api('GET', '/catalogs/trees')
      if (result.ok) {
        this.trees = result.data
      }
      return result
    },
    async loadCurrent(id) {
      if (this.current?.id !== Number(id)) {
        this.current = null
      }
      const result = await api('GET', `/catalogs/${id}`)
      if (result.ok) {
        this.current = result.data
      }
      return result
    },
    // Answers with the content and its errors. A dry run creates nothing.
    // `withPhrases` also imports the phrases that come with florg for it.
    async importFile(json, dryRun, withPhrases = false) {
      const result = await api('POST', '/catalogs/import', {
        json,
        dry_run: dryRun,
        with_phrases: withPhrases,
      })
      if (result.ok && result.data.imported) {
        await this.load()
      }
      return result
    },
    async remove(id) {
      const result = await api('DELETE', `/catalogs/${id}`)
      if (result.ok) {
        await this.load()
      }
      return result
    },
  },
})
