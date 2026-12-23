<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  AppWindow,
  Archive,
  ChevronRight,
  Maximize,
  PanelRight,
  Plus,
  X,
} from "lucide-vue-next";
import { calendar, clock, type Preferences } from "../../time";
import type { Status } from "../organization";
import MarkdownDescription from "../advanced/MarkdownDescription.vue";
import TaskAdvanced from "../advanced/TaskAdvanced.vue";
import TaskChecklist from "./TaskChecklist.vue";
import TaskAttachments from "../../integrations/TaskAttachments.vue";
import TaskContacts from "../../integrations/TaskContacts.vue";
import { useBuildInfo } from "../../buildInfo";
import TaskCalendar from "../../calendar/TaskCalendar.vue";
import TaskReminder from "../../integrations/TaskReminder.vue";
import { useTaskAutosave } from "./useTaskAutosave";
import { useTaskDetailView } from "./useTaskDetailView";
import {
  priorities,
  type ApplyTaskChange,
  type ChecklistItem,
  type Task,
  type TaskTag,
} from "./tasks";

const { googleCalendar } = useBuildInfo();
const props = defineProps<{
  task: Task;
  parentTitle?: string;
  statuses: Status[];
  children: Task[];
  checklist: ChecklistItem[];
  tags: TaskTag[];
  preferences: Preferences;
  zone: string;
  busy: boolean;
  error: string;
  apply: ApplyTaskChange;
}>();
const emit = defineEmits<{ close: []; open: [id: number] }>();

const dialog = ref<HTMLDialogElement>();
const { view, selectView } = useTaskDetailView();
const views = [
  { id: "sidebar", label: "Sidebar", icon: PanelRight },
  { id: "modal", label: "Modal", icon: AppWindow },
  { id: "fullscreen", label: "Full screen", icon: Maximize },
] as const;
const subtaskTitle = ref("");
const tagName = ref("");
const integrationRevision = ref(0);

const {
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
} = useTaskAutosave(props);
const fieldsDisabled = computed(() => props.busy && !isAutosaving.value);

const completedChildren = computed(() => {
  const done = new Set(
    props.statuses
      .filter((status) => status.category === "done")
      .map((status) => status.id),
  );
  return props.children.filter((child) => done.has(child.statusId)).length;
});

onMounted(() => dialog.value?.showModal());
onBeforeUnmount(() => dialog.value?.close());
watch(
  () => props.error,
  (error) => {
    if (error) dialog.value?.scrollTo({ top: 0 });
  },
);

async function leaveTask(childId?: number) {
  if (!(await canLeave())) return;
  if (childId !== undefined) emit("open", childId);
  else emit("close");
}

async function archive() {
  if (await canLeave()) {
    await props.apply({ action: "archive", taskId: props.task.id });
  }
}

function selectStatus(event: Event) {
  const select = event.target as HTMLSelectElement;
  const statusId = Number(select.value);
  select.value = String(props.task.statusId);
  return changeStatus(statusId);
}

function selectPriority(event: Event) {
  const select = event.target as HTMLSelectElement;
  const priority = priorities.find(({ value }) => value === select.value);
  select.value = props.task.priority;
  if (priority && priority.value !== props.task.priority) {
    return props.apply({
      action: "set_priority",
      taskId: props.task.id,
      priority: priority.value,
    });
  }
}

function updateDate(field: "startDate" | "dueDate", event: Event) {
  const input = event.target as HTMLInputElement;
  if (input.validity.badInput || input.validity.rangeOverflow) return;
  draft.value[field] = input.value || null;
}

async function addSubtask() {
  if (
    await props.apply({
      action: "create",
      title: subtaskTitle.value,
      parentTaskId: props.task.id,
    })
  ) {
    subtaskTitle.value = "";
  }
}

async function addTag() {
  if (
    await props.apply({
      action: "add_tag",
      taskId: props.task.id,
      name: tagName.value,
    })
  ) {
    tagName.value = "";
  }
}

function timestamp(value: string) {
  const date = new Date(value);
  return `${calendar(date, props.zone, props.preferences.dateFormat)} · ${clock(date, props.zone, props.preferences.timeFormat)}`;
}
</script>

<template>
  <dialog
    ref="dialog"
    class="task-detail"
    :data-view="view"
    aria-labelledby="task-detail-heading"
    @cancel.prevent="leaveTask()"
  >
    <header class="task-detail-header">
      <small :title="parentTitle">{{
        parentTitle ? "Subtask of " + parentTitle : "Task details"
      }}</small>
      <div class="task-detail-views" role="group" aria-label="Task layout">
        <button
          v-for="option in views"
          :key="option.id"
          type="button"
          :title="option.label"
          :aria-label="option.label"
          :aria-pressed="view === option.id"
          @click="selectView(option.id)"
        >
          <component :is="option.icon" aria-hidden="true" />
        </button>
      </div>
      <button
        type="button"
        class="icon-button"
        aria-label="Close task"
        autofocus
        :disabled="fieldsDisabled"
        @click="leaveTask()"
      >
        <X />
      </button>
      <h2 id="task-detail-heading" :title="task.title">{{ task.title }}</h2>
    </header>
    <div class="task-detail-body">
      <p v-if="error" role="alert" class="project-error">{{ error }}</p>
      <div class="task-fields">
        <fieldset :disabled="fieldsDisabled">
          <label class="task-field task-field-wide"
            >Title
            <input
              v-model="draft.title"
              maxlength="200"
              required
              :aria-invalid="!!titleError"
              @keydown.enter.prevent="flush()"
            />
            <span v-if="titleError" role="alert" class="project-error">{{
              titleError
            }}</span>
          </label>
          <label class="task-field"
            >Status
            <select
              :value="task.statusId"
              :disabled="busy"
              @change="selectStatus"
            >
              <option
                v-for="status in statuses"
                :key="status.id"
                :value="status.id"
              >
                {{ status.name }}
              </option>
            </select>
          </label>
          <label class="task-field"
            >Priority
            <select
              :value="task.priority"
              :disabled="busy"
              @change="selectPriority"
            >
              <option
                v-for="priority in priorities"
                :key="priority.value"
                :value="priority.value"
              >
                {{ priority.label }}
              </option>
            </select>
          </label>
          <label class="task-field"
            >Start date
            <input
              :value="draft.startDate"
              @input="updateDate('startDate', $event)"
              type="date"
              min="0001-01-01"
              max="9999-12-31"
            />
          </label>
          <label class="task-field"
            >Due date
            <input
              :value="draft.dueDate"
              @input="updateDate('dueDate', $event)"
              type="date"
              :min="draft.startDate || '0001-01-01'"
              max="9999-12-31"
            />
          </label>
          <span
            v-if="dateError"
            class="task-field-wide project-error"
            role="alert"
            >{{ dateError }}</span
          >
          <MarkdownDescription v-model="draft.description" />
        </fieldset>
        <div class="advanced-actions">
          <small role="status" class="advanced-help">
            <template v-if="failed">Changes not saved.</template>
            <template v-else-if="pendingChange || isAutosaving"
              >Saving…</template
            >
            <template v-else-if="titleError || dateError"
              >Some changes need attention.</template
            >
            <template v-else>Changes save automatically.</template>
          </small>
          <button v-if="failed" type="button" :disabled="busy" @click="flush">
            Retry
          </button>
          <button
            v-if="failed || titleError || dateError"
            type="button"
            :disabled="busy"
            @click="discard"
          >
            Discard unsaved changes
          </button>
        </div>
      </div>

      <section v-if="task.parentTaskId === null" class="task-detail-section">
        <h3>
          Subtasks
          <span v-if="children.length"
            >{{ completedChildren }}/{{ children.length }}</span
          >
        </h3>
        <ul v-if="children.length" class="task-detail-items">
          <li v-for="child in children" :key="child.id">
            <button
              type="button"
              class="task-child-link"
              :disabled="fieldsDisabled"
              @click="leaveTask(child.id)"
            >
              <span>{{ child.title }}</span>
              <span class="task-child-status">{{
                statuses.find(({ id }) => id === child.statusId)?.name
              }}</span>
              <ChevronRight />
            </button>
          </li>
        </ul>
        <form class="task-entry-form" @submit.prevent="addSubtask">
          <input
            v-model="subtaskTitle"
            aria-label="New subtask title"
            placeholder="New subtask title"
            maxlength="200"
            required
            :disabled="busy"
          />
          <button
            class="project-button"
            :disabled="busy || !subtaskTitle.trim()"
          >
            <Plus /> Add subtask
          </button>
        </form>
      </section>

      <TaskChecklist
        :task-id="task.id"
        :items="checklist"
        :busy="busy"
        :apply="apply"
      />

      <section class="task-detail-section">
        <h3>Tags</h3>
        <ul v-if="tags.length" class="task-tags">
          <li v-for="tag in tags" :key="tag.tagId">
            <span>{{ tag.name }}</span>
            <button
              type="button"
              :aria-label="'Remove tag ' + tag.name"
              :disabled="busy"
              @click="
                apply({
                  action: 'remove_tag',
                  taskId: task.id,
                  tagId: tag.tagId,
                })
              "
            >
              <X />
            </button>
          </li>
        </ul>
        <form class="task-entry-form" @submit.prevent="addTag">
          <input
            v-model="tagName"
            aria-label="New tag"
            placeholder="New tag"
            maxlength="40"
            required
            :disabled="busy"
          />
          <button class="project-button" :disabled="busy || !tagName.trim()">
            <Plus /> Add tag
          </button>
        </form>
      </section>
    </div>
    <div class="task-detail-extras">
      <TaskAdvanced
        :task="task"
        :revision="integrationRevision"
        :preferences="preferences"
        :zone="zone"
        :busy="busy"
        :apply="apply"
      />

      <TaskContacts :task-id="task.id" @changed="integrationRevision++" />
      <TaskAttachments :task-id="task.id" @changed="integrationRevision++" />
      <TaskCalendar v-if="googleCalendar" :task="task" :zone="zone" />
      <TaskReminder :task-id="task.id" :due-date="task.dueDate" :zone="zone" />

      <dl class="task-timestamps">
        <div>
          <dt>Created</dt>
          <dd>
            <time :datetime="task.createdAt">{{
              timestamp(task.createdAt)
            }}</time>
          </dd>
        </div>
        <div>
          <dt>Updated</dt>
          <dd>
            <time :datetime="task.updatedAt">{{
              timestamp(task.updatedAt)
            }}</time>
          </dd>
        </div>
        <div v-if="task.completedAt">
          <dt>Completed</dt>
          <dd>
            <time :datetime="task.completedAt">{{
              timestamp(task.completedAt)
            }}</time>
          </dd>
        </div>
      </dl>
      <button
        type="button"
        class="project-button"
        :disabled="busy"
        @click="archive"
      >
        <Archive /> Archive
        {{ task.parentTaskId === null ? "task" : "subtask" }}
      </button>
    </div>
  </dialog>
</template>
