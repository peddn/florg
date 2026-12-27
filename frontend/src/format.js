// German display of the ISO dates the backend uses ("2026-09-15").

const dateFormat = new Intl.DateTimeFormat('de-DE', {
  weekday: 'short',
  day: '2-digit',
  month: '2-digit',
  year: 'numeric',
  timeZone: 'UTC',
})

// "Di., 15.09.2026"
export function formatDate(iso) {
  return dateFormat.format(new Date(`${iso}T00:00:00Z`))
}

// A single day or "first – last".
export function formatRange(start, end) {
  return start === end ? formatDate(start) : `${formatDate(start)} – ${formatDate(end)}`
}

const dayMonthFormat = new Intl.DateTimeFormat('de-DE', {
  weekday: 'short',
  day: '2-digit',
  month: '2-digit',
  timeZone: 'UTC',
})

// "Di., 15.09."
export function formatDayMonth(iso) {
  return dayMonthFormat.format(new Date(`${iso}T00:00:00Z`))
}

// "Di., 15.09. bis Do., 01.10.", or a single day.
export function formatDayMonthRange(start, end) {
  return start === end
    ? formatDayMonth(start)
    : `${formatDayMonth(start)} bis ${formatDayMonth(end)}`
}

// "15.09." and "15.09.2026", for places that name the weekday elsewhere.
export function formatShortDate(iso, withYear = false) {
  const [year, month, day] = iso.split('-')
  return `${day}.${month}.${withYear ? year : ''}`
}

const monthFormat = new Intl.DateTimeFormat('de-DE', {
  month: 'long',
  year: 'numeric',
  timeZone: 'UTC',
})

// "September 2026" for "2026-09"
export function formatMonth(isoMonth) {
  return monthFormat.format(new Date(`${isoMonth}-01T00:00:00Z`))
}

// The lessons of a block: "3. Stunde" or "3.–5. Stunde".
export function periodRange(block) {
  const last = block.first_period + block.duration - 1
  return last === block.first_period ? `${last}. Stunde` : `${block.first_period}.–${last}. Stunde`
}

// Labels of `lesson_block.hints`, short for the list and as a sentence.
const HINTS = {
  free_day: {
    label: 'freier Tag',
    text: 'Der Tag ist unterrichtsfrei. Der Block zählt trotzdem zu den Stunden.',
  },
  off_timetable: {
    label: 'nicht im Stundenplan',
    text: 'Der geteilte Block passt nicht mehr zum Stundenplan. Setze den Tag zurück, wenn er wieder dem Stundenplan folgen soll.',
  },
  collision: {
    label: 'doppelt belegt',
    text: 'Zur selben Zeit hat eine andere Lerngruppe Unterricht.',
  },
}

export function hintLabel(hint) {
  return HINTS[hint]?.label ?? hint
}

export function hintText(hint) {
  return HINTS[hint]?.text ?? hint
}

// What a change did to the lesson blocks, or null if nothing.
export function blockChangesText(changes) {
  const parts = [
    [changes.created, 'neu'],
    [changes.changed, 'geändert'],
    [changes.removed, 'entfernt'],
  ]
    .filter(([count]) => count > 0)
    .map(([count, label]) => `${count} ${label}`)
  return parts.length === 0 ? null : `Unterrichtsblöcke: ${parts.join(', ')}.`
}

// "1 Lerngruppe", "8 Lerngruppen"
export function countOf(count, one, many) {
  return `${count.toLocaleString('de-DE')} ${count === 1 ? one : many}`
}

// Today as an ISO date in local time, comparable with the dates of the API.
export function today() {
  const now = new Date()
  const pad = (value) => String(value).padStart(2, '0')
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`
}

// Labels of `school_free_period.kind`.
export const FREE_PERIOD_KINDS = [
  { value: 'holiday', label: 'Ferien' },
  { value: 'public_holiday', label: 'Feiertag' },
  { value: 'other', label: 'Sonstiges' },
]

export function kindLabel(kind) {
  return FREE_PERIOD_KINDS.find((entry) => entry.value === kind)?.label ?? kind
}

// Labels of `learning_unit.kind` (concept J3).
export const LEARNING_UNIT_KINDS = [
  { value: 'workpiece', label: 'Werkstück' },
  { value: 'course', label: 'Kurs' },
  { value: 'focus_topic', label: 'Themenschwerpunkt' },
]

export function unitKindLabel(kind) {
  return LEARNING_UNIT_KINDS.find((entry) => entry.value === kind)?.label ?? kind
}

// What is wrong with the dates of a learning unit (D-J3), or null.
export function unitHint(unit) {
  if (unit.missing_lessons === unit.lesson_quota) {
    return 'Passt nicht mehr ins Schuljahr.'
  }
  if (unit.missing_lessons > 0) {
    const fitting = unit.lesson_quota - unit.missing_lessons
    return `Nur ${fitting} von ${unit.lesson_quota} Stunden passen ins Schuljahr.`
  }
  if (unit.block_count === 0) {
    return 'Kein eigener Termin, weil die Stunden innerhalb eines Blocks liegen.'
  }
  return null
}

// Labels of `student.form_of_address` (concept S7).
export const FORMS_OF_ADDRESS = [
  { value: 'he', label: 'er' },
  { value: 'she', label: 'sie' },
  { value: 'name_only', label: 'nur Vorname' },
]

export function addressLabel(value) {
  return FORMS_OF_ADDRESS.find((entry) => entry.value === value)?.label ?? value
}

// Levels of a section in a report, from 1 to 5 like the stars (concept S2).
export const LEVEL_LABELS = ['1 Stern', '2 Sterne', '3 Sterne', '4 Sterne', '5 Sterne']

// Labels of `report_type.period` (concept S3).
export const REPORT_PERIODS = [
  { value: 'first_term', label: 'erstes Halbjahr' },
  { value: 'school_year', label: 'ganzes Schuljahr' },
]

export function reportPeriodLabel(value) {
  return REPORT_PERIODS.find((entry) => entry.value === value)?.label ?? value
}

// "Anna Huber", or just the first name if there is no last name.
export function fullName(student) {
  return [student.first_name, student.last_name].filter(Boolean).join(' ')
}
