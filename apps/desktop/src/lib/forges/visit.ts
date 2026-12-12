import type { ProjectForges } from './project-forges.svelte.js';
import type { ProjectLists } from './project-lists.svelte.js';

export async function visit(
  project: string,
  forges: ProjectForges,
  lists: ProjectLists
): Promise<void> {
  await forges.locate(project);
  if (forges.of(project)) {
    await Promise.all([lists.revisit(project), lists.reloadWork(project)]);
  }
}
