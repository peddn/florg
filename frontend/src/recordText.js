// The record list as text, to be pasted into a spreadsheet or a document
// (concept W7). Columns are separated by tabs.

import { countOf, formatDate, formatShortDate, fullName, periodRange } from './format'

const COLUMNS = ['Datum', 'Stunden', 'Lerneinheit', 'Arbeitstechniken', 'Fehlende', 'Bemerkung']

// A tab or a line break in a text would start a new cell or row.
function cell(text) {
  return (text ?? '').replace(/\s+/g, ' ').trim()
}

// "49 Stunden gehalten, 1 Stunde ausgefallen, 2 Stunden ohne Nachweis"
export function totalsText(list) {
  return [
    [list.held_lessons, 'gehalten'],
    [list.cancelled_lessons, 'ausgefallen'],
    [list.open_lessons, 'ohne Nachweis'],
  ]
    .map(([count, label]) => `${countOf(count, 'Stunde', 'Stunden')} ${label}`)
    .join(', ')
}

// What a block without a record says instead.
export function missingText(block) {
  if (block.status !== 'cancelled') {
    return 'kein Nachweis'
  }
  return block.cancel_reason ? `Ausfall: ${block.cancel_reason}` : 'Ausfall'
}

export function periodText(list) {
  return `${formatShortDate(list.from, true)} bis ${formatShortDate(list.to, true)}`
}

function blockRow(block) {
  const { record } = block
  const content = record
    ? [
        record.learning_unit_name ?? 'Ohne Lerneinheit',
        record.techniques.join(', '),
        record.absent_students.map(fullName).join(', '),
        record.remark,
      ]
    : [missingText(block), '', '', '']
  return [formatDate(block.date), periodRange(block), ...content].map(cell).join('\t')
}

export function recordListText(list) {
  const units = list.units.flatMap((unit) => [
    '',
    `${unit.name} (${countOf(unit.lessons, 'Stunde', 'Stunden')})`,
    ...unit.competencies.map((competency) => `${competency.number}\t${cell(competency.text)}`),
  ])
  return [
    `Unterrichtsnachweis ${list.learning_group_name}`,
    `Schuljahr ${list.school_year_name}, ${periodText(list)}`,
    totalsText(list),
    '',
    COLUMNS.join('\t'),
    ...list.blocks.map(blockRow),
    ...(units.length ? ['', 'Lerneinheiten und Kompetenzen', ...units.slice(1)] : []),
  ].join('\n')
}
