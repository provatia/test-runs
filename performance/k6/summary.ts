/** Prints the metrics of a run as JSON, which `lib/k6.ts` reads. */
export function handleSummary(data: { readonly metrics: unknown }) {
  return { stdout: JSON.stringify(data.metrics) };
}
