import type { SearchResponse, SearchResultPaper, SearchSourceReport } from './types'

/**
 * Merge multiple provider sweeps (e.g. the English and Chinese queries) into a
 * single result set. Cross-source duplicates collapse by DOI, else by
 * normalised title + year, so a paper found by both queries appears once.
 */
export function combineSearchResponses(responses: SearchResponse[], queries: string[]): SearchResponse {
  if (responses.length === 1) return responses[0]
  const results: SearchResultPaper[] = []
  const seen = new Set<string>()
  for (const response of responses) {
    for (const item of response.results) {
      const key =
        item.doi?.toLowerCase() ||
        `${item.title.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '')}|${item.year ?? ''}`
      if (seen.has(key)) continue
      seen.add(key)
      results.push(item)
    }
  }
  const reports = new Map<string, SearchSourceReport>()
  for (const response of responses) {
    for (const report of response.reports) {
      const prev = reports.get(report.source)
      if (!prev) {
        reports.set(report.source, { ...report })
        continue
      }
      reports.set(report.source, {
        ...prev,
        count: prev.count + report.count,
        ms: Math.max(prev.ms, report.ms),
        status: prev.status === 'ok' || report.status === 'ok' ? 'ok' : prev.status === 'error' ? prev.status : report.status,
        message: [prev.message, report.message].filter(Boolean).join('；') || prev.message
      })
    }
  }
  const before = responses.reduce((sum, response) => sum + response.totalBeforeDedupe, 0)
  return {
    results,
    reports: [...reports.values()],
    query: queries.join('  +  '),
    tookMs: Math.max(...responses.map((response) => response.tookMs)),
    totalBeforeDedupe: before,
    duplicatesRemoved: Math.max(0, before - results.length)
  }
}
