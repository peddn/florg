// The page of a printed document: A4 with a footer. Browsers without page
// margin boxes (Firefox, Safari) print it without the footer.

import { onBeforeUnmount, watch } from 'vue'

// `title` is a getter. It stands in the footer and names the window, and so
// the PDF file. Applies as long as the component exists.
export function usePrintPage(title) {
  const sheet = new CSSStyleSheet()
  const windowTitle = document.title
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet]

  watch(
    title,
    (text) => {
      document.title = text || windowTitle
      // JSON quotes and escapes the text the way CSS expects it.
      sheet.replaceSync(`@page {
        size: A4 portrait;
        margin: 15mm 16mm 17mm;
        @bottom-left { content: ${JSON.stringify(text ?? '')}; font: 8pt sans-serif; color: #64748b; }
        @bottom-right {
          content: 'Seite ' counter(page) ' von ' counter(pages);
          font: 8pt sans-serif;
          color: #64748b;
        }
      }`)
    },
    { immediate: true },
  )

  onBeforeUnmount(() => {
    document.title = windowTitle
    document.adoptedStyleSheets = document.adoptedStyleSheets.filter((other) => other !== sheet)
  })
}
