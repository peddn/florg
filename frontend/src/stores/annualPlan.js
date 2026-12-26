import { defineStore } from 'pinia'

import { api } from '../api'
import { useCatalogsStore } from './catalogs'
import { useTechniquesStore, useTopicAreasStore } from './masterData'

// The annual plan of one learning group.
export const useAnnualPlanStore = defineStore('annualPlan', {
  state: () => ({
    groupId: null,
    // { lesson_budget, planned_lessons, units }. `null` until loaded.
    plan: null,
  }),
  getters: {
    // Names of the learning units in lower case, to point out a second one.
    presentNames: (state) =>
      new Set((state.plan?.units ?? []).map((unit) => unit.name.toLowerCase())),
  },
  actions: {
    async load(groupId) {
      this.groupId = groupId
      this.plan = null
      return this.change(api('GET', `/learning-groups/${groupId}/learning-units`))
    },
    create(input) {
      return this.change(api('POST', `/learning-groups/${this.groupId}/learning-units`, input))
    },
    // The plan of any learning group, without opening it.
    planOf(groupId) {
      return api('GET', `/learning-groups/${groupId}/learning-units`)
    },
    // Copies learning units of another group to the end of the plan.
    copy(unitIds) {
      return this.change(
        api('POST', `/learning-groups/${this.groupId}/learning-units/copy`, { unit_ids: unitIds }),
      )
    },
    // Answers with the content of a file.
    exportUnits(unitIds) {
      return api('POST', '/learning-units/export', { unit_ids: unitIds })
    },
    // Answers with the content of the file, its errors and, if it was
    // imported, the new plan. `chosen` are places in the file, from 0. A dry
    // run creates nothing.
    async importUnits(json, dryRun, chosen) {
      const groupId = this.groupId
      const result = await api('POST', `/learning-groups/${groupId}/learning-units/import`, {
        json,
        dry_run: dryRun,
        chosen,
      })
      if (result.ok && result.data.plan) {
        // Topic areas, techniques and own competencies may have been created.
        await Promise.all([
          useTopicAreasStore().load(),
          useTechniquesStore().load(),
          useCatalogsStore().loadTrees(),
        ])
        if (groupId === this.groupId) {
          this.plan = result.data.plan
        }
      }
      return result
    },
    update(id, input) {
      return this.change(api('PUT', `/learning-units/${id}`, input))
    },
    // `direction` is 'up' or 'down'.
    move(id, direction) {
      return this.change(api('POST', `/learning-units/${id}/move`, { direction }))
    },
    remove(id) {
      return this.change(api('DELETE', `/learning-units/${id}`))
    },
    // Every request answers with the whole plan. An answer that arrives
    // after another group was opened is ignored.
    async change(request) {
      const groupId = this.groupId
      const result = await request
      if (result.ok && groupId === this.groupId) {
        this.plan = result.data
      }
      return result
    },
  },
})
