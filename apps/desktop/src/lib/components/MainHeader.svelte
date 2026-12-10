<script lang="ts">
  import GitBranch from '@lucide/svelte/icons/git-branch';
  import PanelLeft from '@lucide/svelte/icons/panel-left';
  import type { Snippet } from 'svelte';
  import { Badge } from '#lib/components/ui/badge/index.js';
  import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import { Separator } from '#lib/components/ui/separator/index.js';
  import type { Location } from '#lib/workspace/workspace.svelte.js';

  let {
    location,
    sidebarHidden,
    onToggleSidebar,
    actions
  }: {
    location: Location | null;
    sidebarHidden: boolean;
    onToggleSidebar: () => void;
    actions?: Snippet;
  } = $props();
</script>

<header class="flex h-12 shrink-0 items-center gap-2 border-b px-3">
  <Button
    variant="ghost"
    size="icon-sm"
    title={sidebarHidden ? 'Show the projects' : 'Hide the projects'}
    onclick={onToggleSidebar}
  >
    <PanelLeft />
  </Button>
  {#if location}
    <Separator orientation="vertical" class="data-[orientation=vertical]:h-4" />
    <Breadcrumb.Root class="min-w-0">
      <Breadcrumb.List class="flex-nowrap">
        <Breadcrumb.Item>
          <Breadcrumb.Page class="truncate" title={location.path}>
            {location.project}
          </Breadcrumb.Page>
        </Breadcrumb.Item>
        {#if location.worktree}
          <Breadcrumb.Separator />
          <Breadcrumb.Item>
            <Breadcrumb.Page class="flex items-center gap-1 truncate">
              <GitBranch class="size-3.5" />
              {location.worktree}
            </Breadcrumb.Page>
          </Breadcrumb.Item>
        {/if}
      </Breadcrumb.List>
    </Breadcrumb.Root>
    {#if location.branch}
      <Badge variant="outline" class="max-w-56 truncate font-mono text-muted-foreground">
        {location.branch}
      </Badge>
    {/if}
  {/if}
  <div class="ml-auto flex items-center gap-2">
    {@render actions?.()}
  </div>
</header>
