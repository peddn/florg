// Saves data of the application as a file on the device.

// Turns a name into a part of a file name that every system accepts.
export function fileNamePart(name) {
  return (
    name
      .toLowerCase()
      .replace(/[^\p{L}\p{N}]+/gu, '-')
      .replace(/^-+|-+$/g, '') || 'ohne-name'
  )
}

export function downloadJson(fileName, data) {
  const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' })
  const url = URL.createObjectURL(blob)
  const link = document.createElement('a')
  link.href = url
  link.download = fileName
  link.click()
  // Some browsers start the download only after this task.
  setTimeout(() => URL.revokeObjectURL(url), 10_000)
}
