import { createContext } from 'svelte';
import type { Browser, Folders, TaskStore } from '#lib/backend/backend.js';
import type { TicketLaunch } from '#lib/forges/ticket-launch.svelte.js';
import type { ProjectLists } from '#lib/forges/project-lists.svelte.js';
import type { ProjectForges } from '#lib/forges/project-forges.svelte.js';
import type { Workspace } from '#lib/workspace/workspace.svelte.js';

export const [useWorkspace, provideWorkspace] = createContext<Workspace>();

export const [useFolders, provideFolders] = createContext<Folders>();

export const [useForges, provideForges] = createContext<ProjectForges>();

export const [useLists, provideLists] = createContext<ProjectLists>();

export const [useBrowser, provideBrowser] = createContext<Browser>();

export const [useTicketLaunch, provideTicketLaunch] = createContext<TicketLaunch>();

export const [useTasks, provideTasks] = createContext<TaskStore>();
