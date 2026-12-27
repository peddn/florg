import { defineStore } from 'pinia'

import { api } from '../api'

// The report texts of one learning group and report type.
export const useReportTextsStore = defineStore('reportTexts', {
  state: () => ({
    groupId: null,
    typeId: null,
    // { learning_group_name, subject_name, school_year_name,
    // report_type_name, students: [{ id, first_name, last_name,
    // school_class_name, left_on, text }] }. `null` until loaded.
    list: null,
    // The open student: { text, sections: [{ id, catalog_title, number,
    // title, stars, level, sentences }], suggestion: [{ section_id, level }],
    // notes }. `null` until loaded.
    draft: null,
    // Counts the requests, to ignore answers that arrive too late.
    request: 0,
  }),
  actions: {
    uri(studentId) {
      return `/learning-groups/${this.groupId}/report-texts/${this.typeId}/${studentId}`
    },
    async loadList(groupId, typeId) {
      if (groupId !== this.groupId || typeId !== this.typeId) {
        this.groupId = groupId
        this.typeId = typeId
        this.list = null
      }
      const result = await api('GET', `/learning-groups/${groupId}/report-texts/${typeId}`)
      if (result.ok && groupId === this.groupId && typeId === this.typeId) {
        this.list = result.data
      }
      return result
    },
    async loadDraft(studentId) {
      this.draft = null
      this.request += 1
      const request = this.request
      const result = await api('GET', this.uri(studentId))
      const current = request === this.request
      if (result.ok && current) {
        this.draft = result.data
      }
      return { ...result, current }
    },
    // Answers with the text. Nothing is saved.
    compose(studentId, choices) {
      return api('POST', `${this.uri(studentId)}/compose`, { choices })
    },
    async save(studentId, text) {
      const result = await api('PUT', this.uri(studentId), { text })
      if (result.ok) {
        this.keep(studentId, text)
      }
      return result
    },
    async remove(studentId) {
      const result = await api('DELETE', this.uri(studentId))
      if (result.ok) {
        this.keep(studentId, null)
      }
      return result
    },
    // Updates the list after a change.
    keep(studentId, text) {
      const student = this.list?.students.find(({ id }) => id === studentId)
      if (student) {
        student.text = text
      }
    },
  },
})
