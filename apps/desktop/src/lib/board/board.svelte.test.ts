import { describe, expect, it } from 'vitest';
import type { Stage, Task, Ticket } from '#lib/bindings.js';
import { FakeTaskStore } from '#lib/backend/fake-task-store.js';
import { Board } from './board.svelte.js';

const SHOP = '/code/shop';

async function setup(...titles: string[]) {
  const store = new FakeTaskStore([SHOP]);
  for (const title of titles) await store.create(SHOP, title, '');
  const board = new Board(store, SHOP);
  await board.load();
  return { store, board };
}

function ticket(number: number, body = ''): Ticket {
  return {
    number,
    title: `Issue ${number}`,
    body,
    author: 'GSadee',
    openedAt: '2026-12-10T08:00:00Z',
    url: `https://github.com/Sylius/Sylius/issues/${number}`
  };
}

function settled(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

function titles(tasks: Task[]): string[] {
  return tasks.map((task) => task.title);
}

function column(board: Board, stage: Stage): string[] {
  return titles(board.columns[stage]);
}

function task(board: Board, title: string): Task {
  const found = [...Object.values(board.columns).flat(), ...board.archived].find(
    (task) => task.title === title
  );
  if (found === undefined) throw new Error(`no task ${title}`);
  return found;
}

describe('board', () => {
  it('shows the tasks of the project in four columns', async () => {
    const { store, board } = await setup('Fix the cart', 'Add a coupon');
    await store.move(task(board, 'Add a coupon').id, 'in_review', null, null);

    await board.load();

    expect(column(board, 'todo')).toEqual(['Fix the cart']);
    expect(column(board, 'in_progress')).toEqual([]);
    expect(column(board, 'in_review')).toEqual(['Add a coupon']);
    expect(column(board, 'done')).toEqual([]);
  });

  it('shows a created task at the bottom of to do', async () => {
    const { board } = await setup('First');

    await board.create('Second', 'Totals are wrong');

    expect(column(board, 'todo')).toEqual(['First', 'Second']);
    expect(task(board, 'Second').objective).toBe('Totals are wrong');
  });

  it('says whether a task was created, so the form can be cleared', async () => {
    const { store, board } = await setup();

    expect(await board.create('Fix', '')).toBe(true);
    store.failure = "Julka's data is unavailable";
    expect(await board.create('Other', '')).toBe(false);
  });

  it('refuses a task without a title and writes nothing', async () => {
    const { board } = await setup();

    expect(await board.create('   ', 'Totals are wrong')).toBe(false);

    expect(column(board, 'todo')).toEqual([]);
  });

  it('trims the title and objective of a new task', async () => {
    const { board } = await setup();

    await board.create('  Fix the cart ', ' Totals are wrong  ');

    expect(task(board, 'Fix the cart').objective).toBe('Totals are wrong');
  });

  it('refuses to clear the title of a task', async () => {
    const { board } = await setup('Fix');

    expect(await board.edit(task(board, 'Fix').id, ' ', 'Totals')).toBe(false);

    expect(task(board, 'Fix').objective).toBe('');
  });

  it('is empty once loaded with no task to show, archived ones aside', async () => {
    const store = new FakeTaskStore([SHOP]);
    const board = new Board(store, SHOP);
    expect(board.empty).toBe(false);

    await board.load();
    expect(board.empty).toBe(true);

    await board.create('Fix', '');
    expect(board.empty).toBe(false);

    await board.archive(task(board, 'Fix').id);
    expect(board.empty).toBe(true);
  });

  it('is loaded only once its tasks were read', async () => {
    const store = new FakeTaskStore([SHOP]);
    const board = new Board(store, SHOP);

    expect(board.loaded).toBe(false);
    await board.load();
    expect(board.loaded).toBe(true);
  });

  it('shows the new title and objective of an edited task', async () => {
    const { board } = await setup('Fix');

    expect(await board.edit(task(board, 'Fix').id, 'Fix the cart', 'Totals are wrong')).toBe(true);

    expect(task(board, 'Fix the cart').objective).toBe('Totals are wrong');
  });

  it('moves a task to the place it is dropped in another column', async () => {
    const { board } = await setup('First', 'Second', 'Third');
    await board.move(task(board, 'First').id, 'done', 0);

    await board.move(task(board, 'Third').id, 'done', 0);

    expect(column(board, 'todo')).toEqual(['Second']);
    expect(column(board, 'done')).toEqual(['Third', 'First']);
  });

  it('moves a task down its own column', async () => {
    const { board } = await setup('First', 'Second', 'Third');

    await board.move(task(board, 'First').id, 'todo', 2);

    expect(column(board, 'todo')).toEqual(['Second', 'Third', 'First']);
  });

  it('moves a task between two others of its column', async () => {
    const { board } = await setup('First', 'Second', 'Third');

    await board.move(task(board, 'Third').id, 'todo', 1);

    expect(column(board, 'todo')).toEqual(['First', 'Third', 'Second']);
  });

  it('sends a task to the bottom of another column', async () => {
    const { board } = await setup('First', 'Second');
    await board.sendTo(task(board, 'First').id, 'done');

    await board.sendTo(task(board, 'Second').id, 'done');

    expect(column(board, 'done')).toEqual(['First', 'Second']);
  });

  it('moves a task up and down its column', async () => {
    const { board } = await setup('First', 'Second', 'Third');

    await board.moveUp(task(board, 'Third').id);
    expect(column(board, 'todo')).toEqual(['First', 'Third', 'Second']);

    await board.moveDown(task(board, 'First').id);
    expect(column(board, 'todo')).toEqual(['Third', 'First', 'Second']);
  });

  it('tells whether a task can move up or down', async () => {
    const { board } = await setup('First', 'Second');

    expect(board.canMoveUp(task(board, 'First').id)).toBe(false);
    expect(board.canMoveDown(task(board, 'First').id)).toBe(true);
    expect(board.canMoveUp(task(board, 'Second').id)).toBe(true);
    expect(board.canMoveDown(task(board, 'Second').id)).toBe(false);
  });

  it('shows an archived task only in the archive, and back in its column once unarchived', async () => {
    const { board } = await setup('Fix', 'Other');

    await board.archive(task(board, 'Fix').id);
    expect(column(board, 'todo')).toEqual(['Other']);
    expect(titles(board.archived)).toEqual(['Fix']);

    await board.unarchive(task(board, 'Fix').id);
    expect(column(board, 'todo')).toEqual(['Other', 'Fix']);
    expect(board.archived).toEqual([]);
  });

  it('keeps the board as it was and reports the error when a write fails', async () => {
    const { store, board } = await setup('Fix');
    store.failure = "Julka's data is unavailable";

    await board.create('Second', '');

    expect(column(board, 'todo')).toEqual(['Fix']);
    expect(board.failure).toBe("Julka's data is unavailable");
  });

  it('clears the error once a write succeeds', async () => {
    const { store, board } = await setup('Fix');
    store.failure = "Julka's data is unavailable";
    await board.archive(task(board, 'Fix').id);
    store.failure = null;

    await board.archive(task(board, 'Fix').id);

    expect(board.failure).toBeNull();
    expect(titles(board.archived)).toEqual(['Fix']);
  });

  it('shows the latest tasks when an earlier reading answers last', async () => {
    const { store, board } = await setup('First');
    const release = store.holdList();
    const stale = board.load();
    await settled();

    await board.create('Second', '');
    release();
    await stale;

    expect(column(board, 'todo')).toEqual(['First', 'Second']);
  });

  it('reports a board that cannot be loaded', async () => {
    const store = new FakeTaskStore([SHOP]);
    store.failure = "Julka's data is unavailable";
    const board = new Board(store, SHOP);

    await board.load();

    expect(board.failure).toBe("Julka's data is unavailable");
    expect(column(board, 'todo')).toEqual([]);
  });

  it('shows an imported ticket at the bottom of to do and points at it', async () => {
    const { board } = await setup('First');

    expect(await board.importTicket(ticket(12, 'Totals are wrong'))).toBe(true);

    expect(column(board, 'todo')).toEqual(['First', 'Issue 12']);
    expect(task(board, 'Issue 12').objective).toBe('Totals are wrong');
    expect(board.spotlight).toBe(task(board, 'Issue 12').id);
  });

  it('points at the task of a ticket imported before instead of adding one', async () => {
    const { board } = await setup();
    await board.importTicket(ticket(12));
    const first = task(board, 'Issue 12');
    await board.sendTo(first.id, 'in_review');

    await board.importTicket(ticket(12));

    expect(column(board, 'todo')).toEqual([]);
    expect(column(board, 'in_review')).toEqual(['Issue 12']);
    expect(board.spotlight).toBe(first.id);
  });

  it('opens the archive to point at an archived task of a ticket', async () => {
    const { board } = await setup();
    await board.importTicket(ticket(12));
    const first = task(board, 'Issue 12');
    await board.archive(first.id);

    await board.importTicket(ticket(12));

    expect(board.showingArchive).toBe(true);
    expect(board.spotlight).toBe(first.id);
  });

  it('goes back to the columns to point at a task that is not archived', async () => {
    const { board } = await setup();
    board.showingArchive = true;

    await board.importTicket(ticket(12));

    expect(board.showingArchive).toBe(false);
  });

  it('stops pointing at a task after the next change', async () => {
    const { board } = await setup('First');
    await board.importTicket(ticket(12));

    await board.create('Second', '');

    expect(board.spotlight).toBeNull();
  });

  it('reports a failed import and points at nothing', async () => {
    const { store, board } = await setup();
    store.failure = 'disk full';

    expect(await board.importTicket(ticket(12))).toBe(false);

    expect(board.failure).toBe('disk full');
    expect(board.spotlight).toBeNull();
  });
});
