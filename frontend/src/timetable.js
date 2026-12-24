// Helpers for the weekly grid of a timetable.
//
// The grid works with one learning group per place and week of the cycle:
// { 1: groupId, 2: groupId } for weeks A and B, null if there is no lesson.
// The backend stores one entry for "every week" if both are the same.

export const WEEKDAYS = [
  { value: 1, label: 'Montag' },
  { value: 2, label: 'Dienstag' },
  { value: 3, label: 'Mittwoch' },
  { value: 4, label: 'Donnerstag' },
  { value: 5, label: 'Freitag' },
]

// Number of the last lesson of a day. The backend checks the same limit.
export const LAST_PERIOD = 10

export function placeKey(weekday, period) {
  return `${weekday}-${period}`
}

// Entries of the backend as places of the grid.
export function toPlaces(entries) {
  const places = {}
  for (const entry of entries) {
    const place = (places[placeKey(entry.weekday, entry.period)] ??= { 1: null, 2: null })
    for (const week of entry.cycle_week ? [entry.cycle_week] : [1, 2]) {
      place[week] = entry.learning_group_id
    }
  }
  return places
}

// Places of the grid as entries for the backend.
export function toEntries(places) {
  return Object.entries(places).flatMap(([key, place]) => {
    const [weekday, period] = key.split('-').map(Number)
    const entry = (groupId, cycleWeek) => ({
      learning_group_id: groupId,
      weekday,
      period,
      cycle_week: cycleWeek,
    })
    if (place[1] === place[2]) {
      return place[1] === null ? [] : [entry(place[1], null)]
    }
    return [1, 2].filter((week) => place[week] !== null).map((week) => entry(place[week], week))
  })
}

const GROUP_COLORS = [
  'bg-teal-100 text-teal-950',
  'bg-amber-100 text-amber-950',
  'bg-sky-100 text-sky-950',
  'bg-rose-100 text-rose-950',
  'bg-lime-100 text-lime-950',
  'bg-violet-100 text-violet-950',
  'bg-orange-100 text-orange-950',
  'bg-cyan-100 text-cyan-950',
  'bg-fuchsia-100 text-fuchsia-950',
  'bg-slate-200 text-slate-950',
]

// Color of a learning group, by its position in the list of the school year.
export function groupColor(groups, id) {
  const index = groups.findIndex((group) => group.id === id)
  return GROUP_COLORS[Math.max(index, 0) % GROUP_COLORS.length]
}
