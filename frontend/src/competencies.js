// Helpers to show and search the competencies of all catalogs.

// Flattens catalog trees to the sections that contain competencies, in the
// order of the catalogs. `path` names the sections above.
export function sectionsWithCompetencies(catalogs) {
  const found = []
  const visit = (catalog, sections, above) => {
    for (const section of sections) {
      if (section.competencies.length > 0) {
        found.push({
          key: `${catalog.id}/${section.number}`,
          catalogTitle: catalog.title,
          number: section.number,
          title: section.title,
          path: above.map((entry) => entry.title).join(' › '),
          headings: [...above, section]
            .map((entry) => `${entry.number} ${entry.title}`)
            .join(' ')
            .toLowerCase(),
          competencies: section.competencies,
        })
      }
      visit(catalog, section.sections, [...above, section])
    }
  }
  for (const catalog of catalogs) {
    visit(catalog, catalog.sections, [])
  }
  return found
}

// Keeps the competencies that pass `test(competency, section)`. Sections
// without any left are dropped.
export function filterSections(sections, test) {
  return sections
    .map((section) => ({
      ...section,
      competencies: section.competencies.filter((competency) => test(competency, section)),
    }))
    .filter((section) => section.competencies.length > 0)
}

// Whether every word occurs in the text or in a heading above it (K5).
export function matchesSearch(competency, section, search) {
  const text = `${section.headings} ${competency.text.toLowerCase()}`
  return search
    .toLowerCase()
    .split(/\s+/)
    .every((word) => text.includes(word))
}
