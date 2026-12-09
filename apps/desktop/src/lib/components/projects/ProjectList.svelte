<script lang="ts">
  import StatusDot from '#lib/components/StatusDot.svelte';
  import type { SessionStatus } from '#lib/sessions/status.js';
  import Plus from '@lucide/svelte/icons/plus';
  import type { Snippet } from 'svelte';
  import type { Project } from '#lib/bindings.js';

  let {
    projects,
    selected,
    statusOf,
    sessions,
    onSelect,
    onNewSession,
    onAdd,
    onRemove
  }: {
    projects: Project[];
    selected: string | null;
    statusOf: (path: string) => SessionStatus | null;
    sessions: Snippet;
    onSelect: (path: string) => void;
    onNewSession: () => void;
    onAdd: () => void;
    onRemove: (path: string) => void;
  } = $props();
</script>

<nav>
  <h2>Projects</h2>
  <ul>
    {#each projects as project (project.path)}
      <li class={{ selected: project.path === selected }}>
        <button class="project" title={project.path} onclick={() => onSelect(project.path)}>
          <StatusDot status={statusOf(project.path)} />
          {project.name}
        </button>
        {#if project.path === selected}
          <button class="new" title="Start a new session" onclick={onNewSession}>
            <Plus class="size-3.5" />
          </button>
        {/if}
        <button
          class="remove"
          title="Remove {project.name} from Julka"
          onclick={() => onRemove(project.path)}
        >
          ×
        </button>
      </li>
      {#if project.path === selected}
        <li class="sessions">{@render sessions()}</li>
      {/if}
    {/each}
  </ul>
  <button class="add" onclick={onAdd}>+ Project</button>
</nav>

<style>
  nav {
    display: flex;
    flex-direction: column;
    width: 220px;
    padding: 8px;
    border-right: 1px solid #333;
  }

  h2 {
    margin: 4px 8px 8px;
    font-size: 11px;
    color: #999;
    text-transform: uppercase;
  }

  ul {
    flex: 1;
    padding: 0;
    margin: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    border-radius: 4px;
  }

  li:hover,
  .selected {
    background: #2a2a2a;
  }

  .project {
    display: flex;
    flex: 1;
    gap: 8px;
    align-items: center;
    min-width: 0;
    text-align: left;
    background: none;
    border: none;
  }

  .sessions {
    display: block;
  }

  .sessions:hover {
    background: none;
  }

  .new {
    display: flex;
    padding: 4px;
    color: #999;
    background: none;
    border: none;
  }

  .remove {
    visibility: hidden;
    color: #999;
    background: none;
    border: none;
  }

  li:hover .remove {
    visibility: visible;
  }

  .add {
    margin-top: 8px;
  }
</style>
