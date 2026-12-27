// The overview of a student in words and as text to copy (concept P5).

import {
  addressLabel,
  countOf,
  formatDate,
  formatShortDate,
  fullName,
  periodRange,
  today,
} from './format'

const USUAL_STARS = 3

export function classText(year) {
  return year.school_class_name ? `Klasse ${year.school_class_name}` : 'ohne Klasse'
}

// "bis 15.02.2027", "ab 16.02.2027 bis 23.04.2027", "ganzes Schuljahr"
export function membershipText(membership) {
  const parts = []
  if (membership.joined_on) {
    parts.push(`ab ${formatShortDate(membership.joined_on, true)}`)
  }
  if (membership.left_on) {
    parts.push(`bis ${formatShortDate(membership.left_on, true)}`)
  }
  return parts.join(' ') || 'ganzes Schuljahr'
}

// "2 Fehlzeiten, 4 Stunden"
export function absencesText(absences) {
  if (absences.length === 0) {
    return 'Keine Fehlzeiten.'
  }
  const lessons = absences.reduce((sum, absence) => sum + absence.duration, 0)
  return `${countOf(absences.length, 'Fehlzeit', 'Fehlzeiten')}, ${countOf(lessons, 'Stunde', 'Stunden')}`
}

// "12-mal bewertet: 2-mal 5 Sterne, 1-mal 2 Sterne, sonst 3 Sterne". Counts
// only, no average (P5a).
export function starsText(section) {
  const counts = [0, 0, 0, 0, 0]
  for (const { stars } of section.competencies.flatMap(({ observations }) => observations)) {
    counts[stars - 1] += 1
  }
  return starCountsText(counts)
}

// The same from the counts of 1 star, 2 stars and so on.
export function starCountsText(counts) {
  const total = counts.reduce((sum, count) => sum + count, 0)
  if (total === 0) {
    return 'nie bewertet'
  }
  const parts = [5, 4, 2, 1]
    .filter((stars) => counts[stars - 1] > 0)
    .map((stars) => `${counts[stars - 1]}-mal ${countOf(stars, 'Stern', 'Sterne')}`)
  if (parts.length === 0) {
    return `${total}-mal bewertet: immer ${USUAL_STARS} Sterne`
  }
  if (counts[USUAL_STARS - 1] > 0) {
    parts.push(`sonst ${USUAL_STARS} Sterne`)
  }
  return `${total}-mal bewertet: ${parts.join(', ')}`
}

// What stars other than 3 a student got in the block of a note (B8c):
// "1 Stern bei 1.5.2 Arbeiten: führen …"
export function noteStars(year, note) {
  if (note.block_id === null) {
    return []
  }
  return year.sections.flatMap((section) =>
    section.competencies.flatMap(({ text, observations }) =>
      observations
        .filter(({ block_id: id, stars }) => id === note.block_id && stars !== USUAL_STARS)
        .map(
          ({ stars }) =>
            `${countOf(stars, 'Stern', 'Sterne')} bei ${section.number} ${section.title}: ${text}`,
        ),
    ),
  )
}

// "Technik, Jahreszeugnis"
export function reportTextTitle(row) {
  return `${row.subject_name}, ${row.report_type_name}`
}

function noteLines(year) {
  return year.notes.flatMap((note) => [
    [formatDate(note.date), note.learning_group_name].filter(Boolean).join(', '),
    ...noteStars(year, note),
    note.text,
    '',
  ])
}

function sectionLines(section, details) {
  const lines = [`${section.number} ${section.title}, ${starsText(section)}`]
  if (details) {
    for (const { text, observations } of section.competencies) {
      const stars = observations.map((observation) => {
        const count = countOf(observation.stars, 'Stern', 'Sterne')
        return `${formatShortDate(observation.date, true)} ${count}`
      })
      lines.push(`- ${text} ${stars.join(', ')}`)
    }
  }
  return lines
}

function yearLines(year, { details, notes }) {
  return [
    '',
    `Schuljahr ${year.name}, ${classText(year)}`,
    '',
    'Lerngruppen',
    ...(year.memberships.length
      ? year.memberships.map((row) => `${row.learning_group_name}: ${membershipText(row)}`)
      : ['Keine Lerngruppe.']),
    '',
    'Fehlzeiten',
    absencesText(year.absences),
    ...year.absences.map(
      (row) => `${formatDate(row.date)}, ${periodRange(row)}, ${row.learning_group_name}`,
    ),
    '',
    'Sterne',
    ...(year.sections.length
      ? year.sections.flatMap((section) => sectionLines(section, details))
      : ['Keine Bewertungen.']),
    '',
    'Zeugnistexte',
    ...(year.report_texts.length
      ? year.report_texts.flatMap((row) => [`${reportTextTitle(row)}:`, row.text])
      : ['Keine Zeugnistexte.']),
    ...(notes
      ? ['', 'Notizen', ...(year.notes.length ? noteLines(year) : ['Keine Notizen.'])]
      : []),
  ]
}

// `shown.details` adds every single observation, `shown.notes` the notes
// (P5b).
export function overviewText(overview, shown) {
  return [
    `Schülerübersicht ${fullName(overview)}`,
    `Anrede: ${addressLabel(overview.form_of_address)}, Stand ${formatShortDate(today(), true)}`,
    ...overview.years.flatMap((year) => yearLines(year, shown)),
  ]
    .join('\n')
    .trimEnd()
}
