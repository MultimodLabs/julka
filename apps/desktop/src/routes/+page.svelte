<script lang="ts">
  import { untrack } from 'svelte';
  import BoardView from '#lib/components/board/BoardView.svelte';
  import { Board } from '#lib/board/board.svelte.js';
  import NewTaskDialog from '#lib/components/forges/NewTaskDialog.svelte';
  import { visit } from '#lib/forges/visit.js';
  import * as Alert from '#lib/components/ui/alert/index.js';
  import * as Empty from '#lib/components/ui/empty/index.js';
  import { Button } from '#lib/components/ui/button/index.js';
  import ProjectList from '#lib/components/projects/ProjectList.svelte';
  import ResumingView from '#lib/components/projects/ResumingView.svelte';
  import ProjectSessions from '#lib/components/projects/ProjectSessions.svelte';
  import ProjectView from '#lib/components/projects/ProjectView.svelte';
  import type { SessionId } from '#lib/bindings.js';
  import {
    useBrowser,
    useFolders,
    useForges,
    useLists,
    useTasks,
    useTicketLaunch,
    useWorkspace
  } from '#lib/context.js';
  import TicketLaunchDialog from '#lib/components/forges/TicketLaunchDialog.svelte';
  import type { Ticket } from '#lib/bindings.js';
  import * as Resizable from '#lib/components/ui/resizable/index.js';
  import { matching, showsSessions } from '#lib/workspace/search.js';
  import { mostUrgent } from '#lib/workspace/activity.js';
  import { currentPlatform, togglesSidebar } from '#lib/layout/shortcuts.js';
  import MainHeader from '#lib/components/MainHeader.svelte';
  import SessionControls from '#lib/components/session/SessionControls.svelte';

  const workspace = useWorkspace();
  const folders = useFolders();
  const forges = useForges();
  const lists = useLists();
  const browser = useBrowser();
  const ticketLaunch = useTicketLaunch();
  const tasks = useTasks();
  const shownPath = $derived(workspace.current?.path ?? null);
  const board = $derived(shownPath === null ? null : new Board(tasks, shownPath));

  let failure = $state<string | null>(null);
  let query = $state('');
  const searching = $derived(query.trim() !== '');
  const platform = currentPlatform();

  let sidebar = $state<ReturnType<typeof Resizable.Pane>>();
  let sidebarHidden = $state(false);
  let restarting = $state(false);
  let choosingTask = $state(false);

  async function restart(session: SessionId) {
    restarting = true;
    await attempt(async () => {
      await workspace.restart(session);
    });
    restarting = false;
  }

  function toggleSidebar() {
    if (sidebar?.isCollapsed()) {
      sidebar.expand();
    } else {
      sidebar?.collapse();
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (togglesSidebar(event, platform)) {
      event.preventDefault();
      toggleSidebar();
    }
  }

  function visibleGroups(path: string) {
    return matching(workspace.groupsOf(path, searching), query);
  }

  $effect(() => {
    const project = workspace.current?.path;
    if (project) {
      untrack(() => {
        void visit(project, forges, lists);
      });
    }
  });

  function startTicket(project: string, ticket: Ticket) {
    void attempt(() => ticketLaunch.prepare(project, ticket));
  }

  function openInBrowser(url: string) {
    void attempt(() => browser.open(url));
  }

  $effect(() => {
    if (searching) {
      void workspace.loadPastForSearch();
    }
  });

  async function attempt(action: () => Promise<void>) {
    failure = null;
    try {
      await action();
    } catch (error) {
      failure = error instanceof Error ? error.message : String(error);
    }
  }

  function addProject() {
    return attempt(async () => {
      const folder = await folders.pick();
      if (folder !== null) {
        await workspace.addProject(folder);
      }
    });
  }

  function removeProject(path: string) {
    return attempt(() => workspace.removeProject(path));
  }

  function startSession() {
    return attempt(async () => {
      await workspace.startClaude();
    });
  }

  function closeSession(session: SessionId) {
    return attempt(() => workspace.closeSession(session));
  }
</script>

<svelte:window onkeydown={onKeydown} />

<TicketLaunchDialog launch={ticketLaunch} />

<Resizable.PaneGroup direction="horizontal" autoSaveId="julka-sidebar">
  <Resizable.Pane
    bind:this={sidebar}
    defaultSize={20}
    minSize={12}
    maxSize={45}
    collapsible
    collapsedSize={0}
    onCollapse={() => (sidebarHidden = true)}
    onExpand={() => (sidebarHidden = false)}
  >
    <ProjectList
      bind:query
      projects={workspace.projects}
      current={workspace.current?.path ?? null}
      projectSelected={workspace.currentSession === null && workspace.currentPast === null}
      folded={(path: string) => !searching && workspace.isFolded(path)}
      statusOf={(path: string) => mostUrgent(visibleGroups(path))}
      onSelect={(path: string) =>
        searching ? workspace.select(path) : workspace.clickProject(path)}
      expandable={(path: string) =>
        showsSessions(visibleGroups(path), {
          inView: path === workspace.current?.path,
          searching,
          pending: !workspace.hasLoadedPast(path) || workspace.pastFailureOf(path) !== null
        })}
      onToggle={(path: string) => !searching && workspace.toggleProject(path)}
      onNewSession={(path: string) => {
        workspace.select(path);
        void startSession();
      }}
      onAdd={addProject}
      onRemove={removeProject}
    >
      {#snippet sessions(path: string)}
        <ProjectSessions
          groups={visibleGroups(path)}
          {searching}
          loadsPast={path === workspace.current?.path}
          pastLoaded={workspace.hasLoadedPast(path)}
          pastFailure={workspace.pastFailureOf(path)}
          selectedSession={workspace.currentSession?.id ?? null}
          selectedPast={workspace.currentPast?.id ?? null}
          onOpen={(session: SessionId) => workspace.openSession(session)}
          onClose={closeSession}
          resumingPast={(session: string) => workspace.isResuming(session)}
          pastFailed={(session: string) => workspace.resumeFailureOf(session) !== null}
          onOpenPast={(session: string) => void workspace.openPast(path, session)}
          onRemoveWorktree={(folder: string) =>
            attempt(() => workspace.removeWorktree(path, folder))}
          onOpenWorktree={(folder: string) => attempt(() => workspace.openWorktree(path, folder))}
          onNewSessionIn={(folder: string) =>
            attempt(async () => {
              await workspace.startClaudeIn(path, folder);
            })}
        />
      {/snippet}
    </ProjectList>
  </Resizable.Pane>
  <Resizable.Handle />
  <Resizable.Pane defaultSize={80}>
    <main class="flex h-full min-w-0 flex-col">
      <MainHeader location={workspace.location} {sidebarHidden} onToggleSidebar={toggleSidebar}>
        {#snippet actions()}
          {#if workspace.currentSession}
            {@const session = workspace.currentSession}
            <SessionControls
              status={session.status}
              running={session.conversation.outcome === 'running'}
              starting={restarting || workspace.startingInView}
              onStop={() => session.stop()}
              onRestart={() => restart(session.id)}
            />
          {/if}
        {/snippet}
      </MainHeader>
      {#if failure}
        <Alert.Root variant="destructive" class="mx-3 mt-2 w-auto">
          <Alert.Description>{failure}</Alert.Description>
        </Alert.Root>
      {/if}
      {#if workspace.current && workspace.currentPast}
        {#key workspace.currentPast.id}
          <ResumingView
            past={workspace.currentPast}
            failure={workspace.resumeFailureOf(workspace.currentPast.id)}
            onRetry={() => {
              if (workspace.current && workspace.currentPast) {
                void workspace.openPast(workspace.current.path, workspace.currentPast.id);
              }
            }}
          />
        {/key}
      {:else if workspace.current}
        {@const project = workspace.current}
        {@const forge = forges.of(project.path) ?? null}
        {#snippet projectView()}
          <ProjectView
            {project}
            displayPath={workspace.displayPath(project.path)}
            {forge}
            session={workspace.currentSession}
            launching={workspace.startingInView}
            onStart={async () => {
              await workspace.startClaude();
            }}
          />
        {/snippet}
        {#key workspace.currentSession?.id ?? project.path}
          {#if workspace.currentSession || workspace.startingInView}
            {@render projectView()}
          {:else if board}
            <BoardView {project} {board} onOpen={openInBrowser}>
              {#snippet actions()}
                <Button
                  variant="outline"
                  size="sm"
                  onclick={() =>
                    attempt(async () => {
                      await workspace.startClaude();
                    })}
                >
                  Start Claude
                </Button>
                {#if forge}
                  <Button variant="outline" size="sm" onclick={() => (choosingTask = true)}>
                    From an issue
                  </Button>
                {/if}
              {/snippet}
            </BoardView>
            {#if forge}
              <NewTaskDialog
                bind:open={choosingTask}
                project={project.path}
                {forge}
                {lists}
                groups={workspace.groupsOf(project.path)}
                onOpen={openInBrowser}
                onMakeTask={(ticket: Ticket) => void board.importTicket(ticket)}
                onStart={(ticket: Ticket) => startTicket(project.path, ticket)}
              />
            {/if}
          {/if}
        {/key}
      {:else}
        <Empty.Root>
          <Empty.Header>
            {#if workspace.projects.length === 0}
              <Empty.Title>No project yet</Empty.Title>
              <Empty.Description>Add a project to start.</Empty.Description>
            {:else}
              <Empty.Title>No project selected</Empty.Title>
              <Empty.Description>Pick a project on the left.</Empty.Description>
            {/if}
          </Empty.Header>
          {#if workspace.projects.length === 0}
            <Empty.Content>
              <Button size="sm" onclick={addProject}>Add a project</Button>
            </Empty.Content>
          {/if}
        </Empty.Root>
      {/if}
    </main>
  </Resizable.Pane>
</Resizable.PaneGroup>
