/**
 * The bundled main-thread fallback for PDF.js.
 *
 * pdfjs-dist ships `build/pdf.worker.min.mjs` without type declarations. It is
 * imported for its side effect: it installs `globalThis.pdfjsWorker`, which is
 * what PDF.js looks for when module workers are unavailable (for example when
 * the packaged renderer is served from `file://`).
 */
declare module 'pdfjs-dist/build/pdf.worker.min.mjs' {
  export const WorkerMessageHandler: unknown
}
