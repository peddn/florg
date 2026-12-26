import { defineStore } from 'pinia'

import { api } from '../api'

const PATH = '/own-competencies'

// Sections and competencies the teacher wrote.
export const useOwnCompetenciesStore = defineStore('ownCompetencies', {
  state: () => ({
    // [{ id, number, title, competencies: [{ id, text }] }]. `null` until
    // loaded.
    sections: null,
    count: 0,
  }),
  actions: {
    load() {
      return this.change(api('GET', PATH))
    },
    createSection(title) {
      return this.change(api('POST', `${PATH}/sections`, { title }))
    },
    updateSection(id, title) {
      return this.change(api('PUT', `${PATH}/sections/${id}`, { title }))
    },
    removeSection(id) {
      return this.change(api('DELETE', `${PATH}/sections/${id}`))
    },
    createCompetency(sectionId, text) {
      return this.change(api('POST', `${PATH}/sections/${sectionId}/competencies`, { text }))
    },
    updateCompetency(id, text) {
      return this.change(api('PUT', `${PATH}/competencies/${id}`, { text }))
    },
    removeCompetency(id) {
      return this.change(api('DELETE', `${PATH}/competencies/${id}`))
    },
    // Every request answers with the whole tree.
    async change(request) {
      const result = await request
      if (result.ok) {
        this.sections = result.data.sections
        this.count = result.data.competency_count
      }
      return result
    },
  },
})
