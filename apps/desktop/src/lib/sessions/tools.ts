const SUMMARY_FIELDS = ['command', 'file_path', 'path', 'pattern', 'url', 'query', 'description'];

export function toolSummary(input: unknown): string {
  if (typeof input !== 'object' || input === null) return '';
  const fields = input as Record<string, unknown>;
  const shown = SUMMARY_FIELDS.map((field) => fields[field]).find(
    (value) => typeof value === 'string' && value !== ''
  );
  return typeof shown === 'string' ? shown : '';
}
