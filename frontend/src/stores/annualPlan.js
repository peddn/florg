import { defineStore } from 'pinia'

import { api } from '../api'

// The annual plan of one learning group.
export const useAnnualPlanStore = defineStore('annualPlan', {
  state: () => ({
    groupId: null,
    // { lesson_budget, planned_lessons, units }. `null` until loaded.
    plan: null,
  }),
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
