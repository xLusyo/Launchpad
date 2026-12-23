import { computed, nextTick, ref, shallowRef, watch } from "vue";
import type { ApplyTaskChange, Task, TaskChange, TaskDetails } from "./tasks";

type EditableTask = TaskDetails & Pick<Task, "id" | "recurrence">;

function taskDraft(task: EditableTask) {
  return {
    title: task.title,
    description: task.description,
    startDate: task.startDate,
    dueDate: task.dueDate,
  };
}

export function useTaskAutosave(props: {
  task: EditableTask;
  busy: boolean;
  apply: ApplyTaskChange;
}) {
  const draft = ref(taskDraft(props.task));
  const backgroundSave = shallowRef<Promise<boolean>>();
  const isAutosaving = computed(() => !!backgroundSave.value);
  const failed = ref(false);
  let submitted: TaskChange | undefined;

  // Calendar sync can move the deadline while the task dialog is open.
  watch(
    () => props.task.dueDate,
    (dueDate, previous) => {
      if (submitted?.action === "edit" && submitted.details.dueDate === dueDate)
        return;
      if (draft.value.dueDate === previous) draft.value.dueDate = dueDate;
    },
  );

  const titleError = computed(() =>
    draft.value.title.trim() ? "" : "Enter a task title.",
  );
  const dateError = computed(() => {
    const { startDate, dueDate } = draft.value;
    if (startDate && dueDate && startDate > dueDate)
      return "The due date must be on or after the start date.";
    if (!dueDate && props.task.recurrence)
      return "Turn off the repeat schedule before clearing the due date.";
    return "";
  });

  const pendingChange = computed<TaskChange | undefined>(() => {
    const task = props.task;
    const title = draft.value.title.trim() || task.title;
    const { description } = draft.value;
    const { startDate, dueDate } = dateError.value ? task : draft.value;
    if (
      title !== task.title ||
      startDate !== task.startDate ||
      dueDate !== task.dueDate
    ) {
      return {
        action: "edit",
        taskId: task.id,
        details: {
          title,
          description,
          startDate,
          dueDate,
          priority: task.priority,
          statusId: task.statusId,
        },
      };
    }
    if (description !== task.description)
      return { action: "set_description", taskId: task.id, description };
  });

  watch(
    draft,
    () => {
      failed.value = false;
    },
    { deep: true },
  );

  watch(
    [pendingChange, () => props.busy, isAutosaving, failed],
    (_, __, onCleanup) => {
      if (
        props.busy ||
        isAutosaving.value ||
        failed.value ||
        !pendingChange.value
      )
        return;

      const timer = setTimeout(async () => {
        backgroundSave.value = savePending();
        try {
          await backgroundSave.value;
        } finally {
          backgroundSave.value = undefined;
        }
      }, 500);
      onCleanup(() => clearTimeout(timer));
    },
  );

  async function savePending() {
    if (props.busy) return false;
    const change = pendingChange.value;
    if (!change) return true;
    submitted = change;
    try {
      const saved = await props.apply(change);
      await nextTick();
      failed.value = !saved && pendingChange.value === change;
      return saved;
    } finally {
      submitted = undefined;
    }
  }

  async function flush() {
    if (backgroundSave.value && !(await backgroundSave.value)) return false;
    return savePending();
  }

  async function canLeave() {
    return (await flush()) && !titleError.value && !dateError.value;
  }

  async function changeStatus(statusId: number) {
    if (statusId === props.task.statusId) return;
    // Recurring tasks copy the saved fields when they enter a done status.
    if (await flush()) {
      await props.apply({
        action: "set_status",
        taskId: props.task.id,
        statusId,
      });
    }
  }

  function discard() {
    draft.value = taskDraft(props.task);
  }

  return {
    draft,
    titleError,
    dateError,
    pendingChange,
    isAutosaving,
    failed,
    flush,
    canLeave,
    changeStatus,
    discard,
  };
}
