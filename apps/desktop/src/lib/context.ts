import { createContext } from 'svelte';
import type { Folders } from '#lib/backend/backend.js';
import type { ProjectForges } from '#lib/forges/project-forges.svelte.js';
import type { Workspace } from '#lib/workspace/workspace.svelte.js';

export const [useWorkspace, provideWorkspace] = createContext<Workspace>();

export const [useFolders, provideFolders] = createContext<Folders>();

export const [useForges, provideForges] = createContext<ProjectForges>();
