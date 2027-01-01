import { describe, expect, it } from 'vitest';
import type { Ticket } from '#lib/bindings.js';
import { FakeTaskStore } from './fake-task-store.js';

const SHOP = '/code/shop';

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

function titles(tasks: { title: string }[]): string[] {
  return tasks.map((task) => task.title);
}

describe('fake task store', () => {
  it('lists a created task to do', async () => {
    const store = new FakeTaskStore([SHOP]);

    const created = await store.create(SHOP, 'Fix the cart', 'Totals are wrong');

    expect(created.stage).toBe('todo');
    expect(await store.list(SHOP)).toEqual([created]);
  });

  it('refuses a task of an unknown project', async () => {
    const store = new FakeTaskStore([SHOP]);

    await expect(store.create('/code/unknown', 'Fix', '')).rejects.toThrow(
      '/code/unknown is not a Julka project'
    );
  });

  it('matches a project path however it ends', async () => {
    const store = new FakeTaskStore([SHOP]);
    await store.create('/code/shop/', 'Fix', '');

    expect(titles(await store.list(SHOP))).toEqual(['Fix']);
  });

  it('lists only the tasks of the project asked', async () => {
    const store = new FakeTaskStore([SHOP, '/code/blog']);
    await store.create(SHOP, 'Shop task', '');
    await store.create('/code/blog', 'Blog task', '');

    expect(titles(await store.list(SHOP))).toEqual(['Shop task']);
  });

  it('keeps a new title and objective', async () => {
    const store = new FakeTaskStore([SHOP]);
    const task = await store.create(SHOP, 'Fix', '');

    await store.update(task.id, 'Fix the cart', 'Totals are wrong');

    const [updated] = await store.list(SHOP);
    expect([updated.title, updated.objective]).toEqual(['Fix the cart', 'Totals are wrong']);
  });

  it('lists new tasks at the bottom', async () => {
    const store = new FakeTaskStore([SHOP]);
    await store.create(SHOP, 'First', '');
    await store.create(SHOP, 'Second', '');

    expect(titles(await store.list(SHOP))).toEqual(['First', 'Second']);
  });

  it('moves a task between two others', async () => {
    const store = new FakeTaskStore([SHOP]);
    const first = await store.create(SHOP, 'First', '');
    const second = await store.create(SHOP, 'Second', '');
    const third = await store.create(SHOP, 'Third', '');

    await store.move(third.id, 'todo', first.id, second.id);

    expect(titles(await store.list(SHOP))).toEqual(['First', 'Third', 'Second']);
  });

  it('moves a task above the first one', async () => {
    const store = new FakeTaskStore([SHOP]);
    const first = await store.create(SHOP, 'First', '');
    const second = await store.create(SHOP, 'Second', '');

    await store.move(second.id, 'todo', null, first.id);

    expect(titles(await store.list(SHOP))).toEqual(['Second', 'First']);
  });

  it('keeps the stage a task is moved to', async () => {
    const store = new FakeTaskStore([SHOP]);
    const task = await store.create(SHOP, 'Fix', '');

    await store.move(task.id, 'in_review', null, null);

    expect((await store.list(SHOP))[0].stage).toBe('in_review');
  });

  it('refuses neighbours given in the wrong order', async () => {
    const store = new FakeTaskStore([SHOP]);
    const first = await store.create(SHOP, 'First', '');
    const second = await store.create(SHOP, 'Second', '');
    const third = await store.create(SHOP, 'Third', '');

    await expect(store.move(third.id, 'todo', second.id, first.id)).rejects.toThrow(
      'the task above must come before the task below'
    );
    expect(titles(await store.list(SHOP))).toEqual(['First', 'Second', 'Third']);
  });

  it('refuses a neighbour that is not in the column', async () => {
    const store = new FakeTaskStore([SHOP, '/code/blog']);
    const blog = await store.create('/code/blog', 'Blog task', '');
    const archived = await store.create(SHOP, 'Archived', '');
    const task = await store.create(SHOP, 'Fix', '');
    await store.archive(archived.id);

    for (const [stage, neighbour] of [
      ['todo', blog.id],
      ['todo', archived.id],
      ['todo', task.id],
      ['done', 42]
    ] as const) {
      await expect(store.move(task.id, stage, neighbour, null)).rejects.toThrow(
        `task ${neighbour} is not in that column`
      );
    }
  });

  it('puts an unarchived task at the bottom of its column', async () => {
    const store = new FakeTaskStore([SHOP]);
    const first = await store.create(SHOP, 'First', '');
    await store.create(SHOP, 'Second', '');
    await store.archive(first.id);

    await store.unarchive(first.id);

    expect(titles(await store.list(SHOP))).toEqual(['Second', 'First']);
  });

  it('lists an archived task only in the archive, and back once unarchived', async () => {
    const store = new FakeTaskStore([SHOP]);
    const task = await store.create(SHOP, 'Fix', '');

    await store.archive(task.id);
    expect(await store.list(SHOP)).toEqual([]);
    expect(titles(await store.listArchived(SHOP))).toEqual(['Fix']);

    await store.unarchive(task.id);
    expect(titles(await store.list(SHOP))).toEqual(['Fix']);
    expect(await store.listArchived(SHOP)).toEqual([]);
  });

  it('refuses to change a task that no longer exists', async () => {
    const store = new FakeTaskStore([SHOP]);

    for (const refused of [
      store.update(42, 'Fix', ''),
      store.move(42, 'done', null, null),
      store.archive(42),
      store.unarchive(42)
    ]) {
      await expect(refused).rejects.toThrow('task 42 no longer exists');
    }
  });

  it('fails every call while it is told to fail', async () => {
    const store = new FakeTaskStore([SHOP]);
    store.failure = "Julka's data is unavailable";

    await expect(store.list(SHOP)).rejects.toThrow("Julka's data is unavailable");
    await expect(store.create(SHOP, 'Fix', '')).rejects.toThrow("Julka's data is unavailable");
  });

  it('makes a to do task from a ticket', async () => {
    const store = new FakeTaskStore([SHOP]);

    const imported = await store.importTicket(SHOP, ticket(12, 'Totals are wrong'));

    expect(imported).toMatchObject({
      title: 'Issue 12',
      objective: 'Totals are wrong',
      stage: 'todo',
      ticket: { number: 12, url: 'https://github.com/Sylius/Sylius/issues/12' }
    });
    expect(await store.list(SHOP)).toEqual([imported]);
  });

  it('gives back the task of a ticket imported before', async () => {
    const store = new FakeTaskStore([SHOP]);
    const first = await store.importTicket(SHOP, ticket(12));
    await store.archive(first.id);

    const again = await store.importTicket(SHOP, ticket(12, 'Edited since'));

    expect(again).toEqual({ ...first, archived: true });
    expect(await store.listArchived(SHOP)).toEqual([again]);
  });

  it('makes one task per project for the same ticket number', async () => {
    const store = new FakeTaskStore([SHOP, '/code/blog']);
    const shop = await store.importTicket(SHOP, ticket(12));

    const blog = await store.importTicket('/code/blog', ticket(12));

    expect(blog.id).not.toBe(shop.id);
  });

  it('refuses a ticket of an unknown project', async () => {
    const store = new FakeTaskStore([SHOP]);

    await expect(store.importTicket('/code/unknown', ticket(12))).rejects.toThrow(
      '/code/unknown is not a Julka project'
    );
  });

  it('makes a task without ticket when created by hand', async () => {
    const store = new FakeTaskStore([SHOP]);

    const created = await store.create(SHOP, 'Fix', '');

    expect(created.ticket).toBeNull();
  });
});
