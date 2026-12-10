const SUMMARY_FIELDS = ['command', 'file_path', 'path', 'pattern', 'url', 'query', 'description'];

export function toolSummary(input: unknown): string {
  if (typeof input !== 'object' || input === null) return '';
  const fields = input as Record<string, unknown>;
  const shown = SUMMARY_FIELDS.map((field) => fields[field]).find(
    (value) => typeof value === 'string' && value !== ''
  );
  return typeof shown === 'string' ? shown : '';
}

export function toolInputCode(input: unknown): { code: string; lang: 'bash' | 'json' } {
  const command = (input as { command?: unknown } | null)?.command;
  if (typeof command === 'string' && command !== '') {
    return { code: command, lang: 'bash' };
  }
  return { code: JSON.stringify(input, null, 2) ?? '', lang: 'json' };
}

const WHOLE_FENCE = /^```[^\n]*\n([\s\S]*?)\n```$/;

export function toolOutputText(output: string): string {
  const fenced = WHOLE_FENCE.exec(output.trim());
  return fenced !== null && !fenced[1].includes('\n```') ? fenced[1] : output;
}
