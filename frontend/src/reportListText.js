// The report texts of a learning group as text to copy (concept S13).

import { fullName } from './format'

// "Anna Huber, 7a". The class only matters in a group of several classes.
export function studentTitle(student, students) {
  const classes = new Set(students.map((entry) => entry.school_class_name))
  return [fullName(student), classes.size > 1 && student.school_class_name]
    .filter(Boolean)
    .join(', ')
}

export function reportListText(list) {
  const written = list.students.filter((student) => student.text)
  return [
    `Zeugnistexte ${list.learning_group_name}`,
    `${list.subject_name}, ${list.report_type_name}, Schuljahr ${list.school_year_name}`,
    ...written.flatMap((student) => ['', studentTitle(student, list.students), student.text]),
  ].join('\n')
}
