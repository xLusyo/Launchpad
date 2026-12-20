<script setup lang="ts">
import { computed, onMounted, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import {
  Box,
  Building2,
  CalendarDays,
  Eye,
  Folders,
  ListChecks,
  Plus,
  SquarePlus,
  UserRoundPlus,
  X,
} from "lucide-vue-next";
import type { Preferences } from "../time";
import type { CrmRequest } from "../integrations/types";
import type {
  Organization,
  ProjectNavigation,
  Item,
  buildTree,
} from "../projects/organization";
import { formatTaskDate, type Task } from "../projects/tasks/tasks";
import {
  buildCatalog,
  defaultFilters,
  filterCatalog,
  workDates,
  type Sort,
  type TaskCatalogData,
} from "../projects/catalog/catalog";
import type { TimeOverview } from "../projects/advanced/advanced";
import CatalogTaskDetail from "../projects/catalog/CatalogTaskDetail.vue";
import SpaceIcon from "../projects/SpaceIcon.vue";
import { isOpen, summarizeSpaces } from "./dashboard";
import WorkOverview from "./WorkOverview.vue";
import ContactPanel from "./ContactPanel.vue";
import NewTaskDialog from "./NewTaskDialog.vue";
import "./dashboard.css";

const props = defineProps<{
  now: Date;
  zone: string;
  preferences: Preferences;
  organization: Organization;
  tree: ReturnType<typeof buildTree>;
  lists: Pick<Item, "id" | "name">[];
}>();
const emit = defineEmits<{
  navigate: [request: ProjectNavigation];
  crm: [request?: CrmRequest];
  changed: [];
}>();
const catalog = shallowRef<TaskCatalogData>();
const overview = shallowRef<TimeOverview>();
const error = ref("");
const busy = ref(false);
const adding = ref(false);
const addedTo = ref<number>();
const selected = shallowRef<Task>();
const sort = ref<Sort>("due");
const dates = computed(() => workDates(props.now, props.zone));
const tasks = computed(() =>
  catalog.value
    ? buildCatalog(
        catalog.value,
        props.organization.statuses,
        new Map(props.organization.items.map(({ id, name }) => [id, name])),
      )
    : [],
);
const openTasks = computed(() => tasks.value.filter(isOpen));
const visible = computed(() =>
  filterCatalog(
    openTasks.value,
    { ...defaultFilters(), sort: sort.value },
    dates.value,
  ).slice(0, 5),
);
const spaces = computed(() => summarizeSpaces(props.tree, tasks.value));
const actions = [
  {
    label: "New space",
    hint: "Organize projects",
    icon: Box,
    run: () => emit("navigate", { target: "new-space" }),
  },
  {
    label: "New task",
    hint: "Add to a list",
    icon: SquarePlus,
    run: () => (adding.value = true),
  },
  {
    label: "New contact",
    hint: "Add to CRM",
    icon: UserRoundPlus,
    run: () => emit("crm", { kind: "contact" }),
  },
  {
    label: "Calendar",
    hint: "View your schedule",
    icon: CalendarDays,
    run: () => emit("navigate", { target: "calendar" }),
  },
  {
    label: "New company",
    hint: "Add a company",
    icon: Building2,
    run: () => emit("crm", { kind: "company" }),
  },
];

async function load() {
  busy.value = true;
  error.value = "";
  try {
    [catalog.value, overview.value] = await Promise.all([
      invoke<TaskCatalogData>("get_task_catalog"),
      invoke<TimeOverview>("get_time_overview"),
    ]);
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
onMounted(load);

async function stopTimer() {
  if (!overview.value?.running || busy.value) return;
  busy.value = true;
  error.value = "";
  try {
    await invoke("stop_running_timer", {
      taskId: overview.value.running.taskId,
    });
    overview.value = await invoke<TimeOverview>("get_time_overview");
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}

function created(listId: number) {
  addedTo.value = listId;
  adding.value = false;
  emit("changed");
  void load();
}
</script>

<template>
  <section class="dashboard" aria-label="Dashboard">
    <h1 class="sr-only">Dashboard</h1>
    <nav class="quick-actions" aria-label="Quick actions">
      <button
        v-for="(action, index) in actions"
        :key="action.label"
        :data-tone="index"
        @click="action.run"
      >
        <span class="action-icon"><component :is="action.icon" /></span>
        <span
          ><strong>{{ action.label }}</strong
          ><small>{{ action.hint }}</small></span
        >
      </button>
    </nav>
    <div v-if="addedTo" class="task-created">
      <span role="status">Task added</span>
      <button
        class="dash-link"
        @click="emit('navigate', { target: 'item', itemId: addedTo })"
      >
        Open list
      </button>
      <button
        class="icon-button"
        aria-label="Dismiss"
        @click="addedTo = undefined"
      >
        <X />
      </button>
    </div>
    <div v-if="error" role="alert" class="project-error">
      {{ error }} <button :disabled="busy" @click="load">Retry</button>
    </div>
    <p v-if="busy && !catalog" role="status">Loading tasks…</p>
    <div class="dashboard-grid">
      <section v-if="catalog" class="dash-panel" aria-labelledby="tasks-title">
        <header class="panel-heading">
          <h2 id="tasks-title">
            My tasks <span>{{ openTasks.length }}</span>
          </h2>
          <select
            v-if="openTasks.length"
            v-model="sort"
            aria-label="Sort open tasks"
          >
            <option value="due">Due date</option>
            <option value="priority">Priority</option>
            <option value="updated">Last updated</option>
            <option value="title">Task name</option>
          </select>
          <button
            class="dash-link"
            aria-label="View all tasks"
            @click="emit('navigate', { target: 'everything' })"
          >
            View all
          </button>
        </header>
        <ul v-if="visible.length" class="dash-tasks">
          <li v-for="{ task, listName } in visible" :key="task.id">
            <button @click="selected = task" :title="task.title">
              <span>
                <strong>{{ task.title }}</strong>
                <small>
                  <span>{{ listName }}</span>
                  <time
                    v-if="task.dueDate"
                    :datetime="task.dueDate"
                    :class="{ late: task.dueDate < dates.today }"
                  >
                    <CalendarDays />
                    {{
                      task.dueDate === dates.today
                        ? "Due today"
                        : "Due " +
                          formatTaskDate(task.dueDate, preferences.dateFormat)
                    }}
                  </time>
                </small>
              </span>
              <span class="task-eye"><Eye /></span>
            </button>
          </li>
        </ul>
        <div v-else class="dash-empty" data-tone="1">
          <ListChecks />
          <strong>No open tasks</strong>
          <p>
            {{
              lists.length
                ? "Add a task to a list to see it here."
                : "Tasks from all your lists will appear here."
            }}
          </p>
          <button class="dash-link" @click="adding = true">
            <Plus /> New task
          </button>
        </div>
      </section>
      <section class="dash-panel" aria-labelledby="spaces-title">
        <header class="panel-heading">
          <h2 id="spaces-title">
            Project spaces <span>{{ spaces.length }}</span>
          </h2>
          <button
            class="dash-link"
            aria-label="View all project spaces"
            @click="emit('navigate', { target: 'overview' })"
          >
            View all
          </button>
          <button
            class="panel-add"
            title="New space"
            aria-label="New space"
            @click="emit('navigate', { target: 'new-space' })"
          >
            <Plus />
          </button>
        </header>
        <div v-if="spaces.length" class="spaces-grid">
          <button
            v-for="space in spaces.slice(0, 6)"
            :key="space.id"
            class="dash-tile"
            :title="space.name"
            @click="emit('navigate', { target: 'item', itemId: space.id })"
          >
            <SpaceIcon :id="space.id" />
            <strong>{{ space.name }}</strong>
            <small
              >{{ space.lists }} {{ space.lists === 1 ? "list" : "lists"
              }}<template v-if="catalog">
                · {{ space.open }} open
                {{ space.open === 1 ? "task" : "tasks" }}</template
              ></small
            >
          </button>
        </div>
        <div v-else class="dash-empty" data-tone="0">
          <Folders />
          <strong>Create your first space</strong>
          <p>Group related folders and task lists in a space.</p>
          <button
            class="dash-link"
            @click="emit('navigate', { target: 'new-space' })"
          >
            <Plus /> New space
          </button>
        </div>
      </section>
      <WorkOverview
        v-if="overview"
        :tasks="tasks"
        :overview="overview"
        :dates="dates"
        :now="now"
        :busy="busy"
        @work="emit('navigate', { target: 'my-work', bucket: $event })"
        @stop="stopTimer"
      />
      <ContactPanel @crm="emit('crm', $event)" />
    </div>
    <NewTaskDialog
      v-if="adding"
      :lists="lists"
      :spaces="spaces"
      @close="adding = false"
      @created="created"
      @navigate="emit('navigate', $event)"
    />
    <CatalogTaskDetail
      v-if="selected"
      :task-id="selected.id"
      :list-id="selected.listId"
      :preferences="preferences"
      :zone="zone"
      :statuses="
        organization.statuses.filter((s) => s.listId === selected?.listId)
      "
      @changed="emit('changed')"
      @close="
        selected = undefined;
        load();
      "
    />
  </section>
</template>
