import type { Stage } from '#lib/bindings.js';

export const STAGES: { stage: Stage; label: string }[] = [
  { stage: 'todo', label: 'To do' },
  { stage: 'in_progress', label: 'In progress' },
  { stage: 'in_review', label: 'In review' },
  { stage: 'done', label: 'Done' }
];
