import { effectScope, nextTick, reactive } from "vue";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { Task, TaskChange, TaskDetails } from "./tasks";
import { useTaskAutosave } from "./useTaskAutosave";

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

function editor(initial: Partial<TaskDetails & Pick<Task, "recurrence">> = {}) {
  const task = reactive<TaskDetails & Pick<Task, "id" | "recurrence">>({
    id: 4,
    title: "Original",
    description: "",
    statusId: 1,
    priority: "none",
    startDate: null,
    dueDate: null,
    recurrence: null,
    ...initial,
  });
  const apply = vi.fn(async (change: TaskChange) => {
    if (change.action === "edit") Object.assign(task, change.details);
    if (change.action === "set_description")
      task.description = change.description;
    if (change.action === "set_status") task.statusId = change.statusId;
    return true;
  });
  const props = reactive({ task, busy: false, apply });
  const scope = effectScope();
  const autosave = scope.run(() => useTaskAutosave(props))!;
  return { ...autosave, task, apply, props, scope };
}

async function advance(ms: number) {
  await nextTick();
  await vi.advanceTimersByTimeAsync(ms);
}

test("saves status immediately without submitting other fields", async () => {
  const { apply, changeStatus } = editor();
  await changeStatus(2);
  await changeStatus(2);
  expect(apply).toHaveBeenCalledExactlyOnceWith({
    action: "set_status",
    taskId: 4,
    statusId: 2,
  });
});

test("coalesces typing, skips reverted edits and saves an empty description", async () => {
  const { apply, draft, task } = editor();
  draft.value.description = "A";
  await advance(400);
  draft.value.description = "A note";
  await advance(499);
  expect(apply).not.toHaveBeenCalled();
  await advance(1);
  expect(apply).toHaveBeenCalledExactlyOnceWith({
    action: "set_description",
    taskId: 4,
    description: "A note",
  });
  draft.value.description = "A note!";
  await advance(100);
  draft.value.description = "A note";
  await advance(500);
  expect(apply).toHaveBeenCalledTimes(1);
  draft.value.description = "";
  await advance(500);
  expect(task.description).toBe("");
});

test("writes pending text before completion without a second timed save", async () => {
  const { apply, draft, changeStatus } = editor();
  draft.value.description = "Repeat this";
  await advance(200);
  await changeStatus(2);
  await advance(500);
  expect(apply.mock.calls.map(([change]) => change.action)).toEqual([
    "set_description",
    "set_status",
  ]);
});

test("retains text after failure and lets the user retry before leaving", async () => {
  const { apply, draft, failed, canLeave, task } = editor();
  apply.mockResolvedValueOnce(false);
  draft.value.description = "Do not lose";
  await advance(2000);
  expect(failed.value).toBe(true);
  expect(apply).toHaveBeenCalledTimes(1);
  expect(await canLeave()).toBe(true);
  expect(failed.value).toBe(false);
  expect(task.description).toBe("Do not lose");
});

test("closing during a save waits for the latest text, even when reverting to the original", async () => {
  const { apply, task, draft, canLeave } = editor();
  let finish!: () => void;
  apply.mockImplementationOnce(
    () =>
      new Promise<boolean>((resolve) => {
        finish = () => {
          task.description = "First";
          resolve(true);
        };
      }),
  );
  draft.value.description = "First";
  await advance(500);
  draft.value.description = "";
  await advance(800);
  const closing = canLeave();
  expect(apply).toHaveBeenCalledTimes(1);
  finish();
  expect(await closing).toBe(true);
  await advance(500);
  expect(apply).toHaveBeenCalledTimes(2);
  expect(task.description).toBe("");
});

test("waits for another task mutation and cancels timers on disposal", async () => {
  const { props, draft, task, apply, scope } = editor();
  draft.value.description = "After checklist";
  await advance(200);
  props.busy = true;
  await advance(800);
  expect(apply).not.toHaveBeenCalled();
  props.busy = false;
  await advance(500);
  expect(task.description).toBe("After checklist");
  draft.value.description = "Another edit";
  await advance(100);
  scope.stop();
  await advance(500);
  expect(apply).toHaveBeenCalledTimes(1);
});

test("combines title, description and paired dates and preserves the latest priority", async () => {
  const { apply, draft, task } = editor();
  draft.value.title = "  New title  ";
  draft.value.description = "Notes";
  draft.value.startDate = "2028-02-28";
  draft.value.dueDate = "2028-02-29";
  await advance(250);
  task.priority = "high";
  await advance(500);
  expect(apply).toHaveBeenCalledTimes(1);
  expect(task).toMatchObject({
    title: "New title",
    description: "Notes",
    startDate: "2028-02-28",
    dueDate: "2028-02-29",
    priority: "high",
  });
  draft.value.startDate = null;
  draft.value.dueDate = null;
  await advance(500);
  expect(task.startDate).toBeNull();
  expect(task.dueDate).toBeNull();
});

test("keeps invalid fields local while saving valid edits, then flushes corrections on close", async () => {
  const { draft, task, canLeave, titleError, dateError, changeStatus } = editor(
    {
      dueDate: "2027-02-01",
    },
  );
  draft.value.title = "   ";
  draft.value.startDate = "2027-02-02";
  draft.value.description = "Valid";
  await advance(500);
  expect(task.description).toBe("Valid");
  expect(task.title).toBe("Original");
  expect(task.startDate).toBeNull();
  expect(titleError.value).toBeTruthy();
  expect(dateError.value).toBeTruthy();
  expect(await canLeave()).toBe(false);
  await changeStatus(2);
  expect(task.statusId).toBe(2);
  draft.value.title = "Corrected";
  draft.value.dueDate = "2027-02-03";
  expect(await canLeave()).toBe(true);
  expect(task).toMatchObject({
    title: "Corrected",
    startDate: "2027-02-02",
    dueDate: "2027-02-03",
    statusId: 2,
  });
});

test("preserves a recurring deadline and allows discarding an invalid change", async () => {
  const { draft, task, canLeave, dateError, discard } = editor({
    dueDate: "2027-01-31",
    recurrence: "monthly",
  });
  draft.value.dueDate = null;
  draft.value.title = "Still recurring";
  expect(await canLeave()).toBe(false);
  expect(task.title).toBe("Still recurring");
  expect(task.dueDate).toBe("2027-01-31");
  expect(dateError.value).toBeTruthy();
  discard();
  expect(await canLeave()).toBe(true);
  expect(draft.value.dueDate).toBe("2027-01-31");
});

test("a failed title update stays available to retry and prevents closing", async () => {
  const { draft, task, apply, canLeave, failed } = editor();
  draft.value.title = "Retry this";
  apply.mockResolvedValueOnce(false);
  expect(await canLeave()).toBe(false);
  expect(failed.value).toBe(true);
  await advance(1000);
  expect(apply).toHaveBeenCalledTimes(1);
  expect(await canLeave()).toBe(true);
  expect(task.title).toBe("Retry this");
});

test("accepts a synced deadline without writing the previous date back", async () => {
  const { apply, draft, task } = editor({ dueDate: "2027-01-01" });
  task.dueDate = "2027-01-02";
  await advance(500);
  expect(draft.value.dueDate).toBe("2027-01-02");
  expect(apply).not.toHaveBeenCalled();
  draft.value.title = "Revised";
  await advance(500);
  expect(task.dueDate).toBe("2027-01-02");
});

test("clearing a deadline during a save takes precedence over the older result", async () => {
  const { apply, draft, task } = editor();
  apply.mockImplementationOnce(async () => {
    await new Promise((resolve) => setTimeout(resolve, 100));
    task.dueDate = "2027-01-01";
    return true;
  });
  draft.value.dueDate = "2027-01-01";
  await advance(500);
  draft.value.dueDate = null;
  await advance(600);
  expect(apply).toHaveBeenCalledTimes(2);
  expect(task.dueDate).toBeNull();
});
