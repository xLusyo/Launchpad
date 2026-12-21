<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  watch,
} from "vue";
import { Archive, ChevronRight, Plus, X } from "lucide-vue-next";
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
import {
  priorities,
  type ApplyTaskChange,
  type ChecklistItem,
  type Task,
  type TaskDetails,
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
const subtaskTitle = ref("");
const tagName = ref("");
const integrationRevision = ref(0);

function taskDetails(task: Task): TaskDetails {
  return {
    title: task.title,
    description: task.description,
    statusId: task.statusId,
    priority: task.priority,
    startDate: task.startDate,
    dueDate: task.dueDate,
  };
}

const draft = ref(taskDetails(props.task));
const hasChanges = computed(() => {
  const saved = taskDetails(props.task);
  return (Object.keys(saved) as (keyof TaskDetails)[]).some(
    (field) => (draft.value[field] || null) !== (saved[field] || null),
  );
});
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

async function save() {
  const details = {
    ...draft.value,
    title: draft.value.title.trim(),
    startDate: draft.value.startDate || null,
    dueDate: draft.value.dueDate || null,
  };
  if (await props.apply({ action: "edit", taskId: props.task.id, details })) {
    await nextTick();
    draft.value = taskDetails(props.task);
  }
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
    aria-labelledby="task-detail-heading"
    @cancel.prevent="!busy && emit('close')"
  >
    <header class="task-detail-header">
      <div>
        <small>{{
          parentTitle ? "Subtask of " + parentTitle : "Task details"
        }}</small>
        <h2 id="task-detail-heading">{{ task.title }}</h2>
      </div>
      <button
        type="button"
        class="icon-button"
        aria-label="Close task"
        :disabled="busy"
        @click="emit('close')"
      >
        <X />
      </button>
    </header>
    <div class="task-detail-body">
      <p v-if="error" role="alert" class="project-error">{{ error }}</p>
      <form class="task-fields" @submit.prevent="save">
        <fieldset :disabled="busy">
          <label class="task-field task-field-wide"
            >Title
            <input v-model="draft.title" maxlength="200" required />
          </label>
          <label class="task-field"
            >Status
            <select v-model.number="draft.statusId">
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
            <select v-model="draft.priority">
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
              v-model="draft.startDate"
              type="date"
              min="0001-01-01"
              max="9999-12-31"
            />
          </label>
          <label class="task-field"
            >Due date
            <input
              v-model="draft.dueDate"
              type="date"
              :min="draft.startDate || '0001-01-01'"
              max="9999-12-31"
            />
          </label>
          <MarkdownDescription v-model="draft.description" />
        </fieldset>
        <button
          class="primary"
          :disabled="busy || !hasChanges || !draft.title.trim()"
        >
          Save changes
        </button>
      </form>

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
              :disabled="busy || hasChanges"
              @click="emit('open', child.id)"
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
        @click="apply({ action: 'archive', taskId: task.id })"
      >
        <Archive /> Archive
        {{ task.parentTaskId === null ? "task" : "subtask" }}
      </button>
    </div>
  </dialog>
</template>
