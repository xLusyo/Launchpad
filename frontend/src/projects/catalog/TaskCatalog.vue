<script setup lang="ts">
import { computed, nextTick, onMounted, ref, shallowRef, watch } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Preferences } from "../../time";
import type { Item, Status } from "../organization";
import { formatTaskDate, priorities } from "../tasks/tasks";
import CatalogBulk from "./CatalogBulk.vue";
import CatalogFilters from "./CatalogFilters.vue";
import CatalogTaskDetail from "./CatalogTaskDetail.vue";
import SavedViews from "./SavedViews.vue";
import {
  buildCatalog,
  defaultFilters,
  filterCatalog,
  matchesWork,
  workBuckets,
  workDates,
  type BulkChange,
  type CatalogTask,
  type TaskCatalogData,
  type WorkBucket,
} from "./catalog";
import "./catalog.css";

const props = defineProps<{
  mode: "everything" | "my-work";
  lists: Pick<Item, "id" | "name">[];
  statuses: Status[];
  preferences: Preferences;
  zone: string;
  now: Date;
  initialListId: number | null;
  initialBucket: WorkBucket;
  searchRequest: number;
}>();
const emit = defineEmits<{ "open-list": [id: number] }>();

const filters = ref(defaultFilters(props.initialListId));
const filterForm = ref<InstanceType<typeof CatalogFilters>>();
const bucket = ref<WorkBucket>(props.initialBucket);
const data = shallowRef<TaskCatalogData>();
const currentTask = shallowRef<CatalogTask>();
const selected = ref(new Set<number>());
const loading = ref(false);
const changing = ref(false);
const error = ref("");
const notice = ref("");

const dates = computed(() => workDates(props.now, props.zone));
const listNames = computed(
  () => new Map(props.lists.map(({ id, name }) => [id, name])),
);
const catalog = computed(() =>
  data.value ? buildCatalog(data.value, props.statuses, listNames.value) : [],
);
const matches = computed(() =>
  filterCatalog(catalog.value, filters.value, dates.value),
);
const workGroups = computed(
  () =>
    new Map(
      workBuckets.map(({ id }) => [
        id,
        matches.value.filter((row) => matchesWork(row, id, dates.value)),
      ]),
    ),
);
const results = computed(() =>
  props.mode === "my-work"
    ? (workGroups.value.get(bucket.value) ?? [])
    : matches.value,
);
const allSelected = computed(
  () =>
    results.value.length > 0 &&
    results.value.every(({ task }) => selected.value.has(task.id)),
);
const selectedStatuses = computed(() => {
  const listIds = new Set(
    results.value
      .filter(({ task }) => selected.value.has(task.id))
      .map(({ task }) => task.listId),
  );
  if (listIds.size !== 1) return [];
  return props.statuses.filter(({ listId }) => listIds.has(listId));
});
const detailStatuses = computed(() =>
  props.statuses.filter(
    ({ listId }) => listId === currentTask.value?.task.listId,
  ),
);

watch(results, (rows) => {
  const visible = new Set(rows.map(({ task }) => task.id));
  for (const id of selected.value) {
    if (!visible.has(id)) selected.value.delete(id);
  }
});
watch(
  () => props.initialListId,
  (id) => {
    filters.value = defaultFilters(id);
  },
);
watch(
  () => props.initialBucket,
  (value) => {
    bucket.value = value;
  },
);
watch(
  () => props.searchRequest,
  (value) => {
    if (value) void focusSearch();
  },
);

async function focusSearch() {
  filters.value = defaultFilters();
  await nextTick();
  filterForm.value?.focusSearch();
}

async function load() {
  loading.value = true;
  error.value = "";
  try {
    data.value = await invoke<TaskCatalogData>("get_task_catalog");
  } catch (failure) {
    error.value = String(failure);
  } finally {
    loading.value = false;
  }
}
onMounted(() => {
  void load();
  if (props.searchRequest) void focusSearch();
});

function selectTask(id: number, event: Event) {
  if ((event.target as HTMLInputElement).checked) {
    selected.value.add(id);
  } else {
    selected.value.delete(id);
  }
}

function toggleAll() {
  if (allSelected.value) {
    selected.value.clear();
  } else if (results.value.length <= 500) {
    selected.value = new Set(results.value.map(({ task }) => task.id));
  }
}

async function applyBulk(update: BulkChange) {
  changing.value = true;
  error.value = "";
  notice.value = "";
  try {
    const taskIds = [...selected.value];
    await invoke("bulk_change_tasks", { taskIds, update });
    selected.value.clear();
    notice.value = `${taskIds.length} ${taskIds.length === 1 ? "task" : "tasks"} updated.`;
    await load();
  } catch (failure) {
    error.value = String(failure);
  } finally {
    changing.value = false;
  }
}
</script>

<template>
  <section
    class="task-catalog"
    :aria-label="mode === 'everything' ? 'Everything' : 'My Work'"
  >
    <div
      v-if="mode === 'my-work'"
      class="catalog-buckets"
      role="group"
      aria-label="My Work views"
    >
      <button
        v-for="item in workBuckets"
        :key="item.id"
        type="button"
        :aria-pressed="bucket === item.id"
        @click="bucket = item.id"
      >
        {{ item.label }}
        <span class="task-count">{{
          workGroups.get(item.id)?.length ?? 0
        }}</span>
      </button>
    </div>
    <CatalogFilters
      ref="filterForm"
      v-model="filters"
      :lists="lists"
      :tags="data?.tags ?? []"
      :show-deadline="mode === 'everything'"
      @reset="filters = defaultFilters()"
    />
    <SavedViews
      v-if="mode === 'everything'"
      :filters="filters"
      @load="filters = $event"
    />
    <p v-if="error" class="project-error" role="alert">
      {{ error }}
      <button type="button" :disabled="loading || changing" @click="load">
        Refresh
      </button>
    </p>
    <p v-if="notice" class="catalog-notice" role="status">{{ notice }}</p>
    <CatalogTaskDetail
      v-if="currentTask"
      :key="currentTask.task.id"
      :task-id="currentTask.task.id"
      :list-id="currentTask.task.listId"
      :statuses="detailStatuses"
      :preferences="preferences"
      :zone="zone"
      @close="currentTask = undefined"
      @changed="load"
    />
    <p v-if="loading && !data" class="project-empty" role="status">
      Loading tasks…
    </p>
    <p v-else-if="data && !results.length" class="project-empty">
      No tasks match this view.
    </p>
    <template v-else-if="data">
      <CatalogBulk
        v-if="selected.size"
        :count="selected.size"
        :statuses="selectedStatuses"
        :busy="changing || loading"
        @apply="applyBulk"
        @clear="selected.clear()"
      />
      <div class="catalog-result-heading">
        <input
          type="checkbox"
          aria-label="Select all visible tasks"
          :title="
            results.length > 500
              ? 'Filter to 500 tasks or fewer to select all'
              : undefined
          "
          :checked="allSelected"
          :indeterminate="selected.size > 0 && !allSelected"
          :disabled="results.length > 500 || changing || loading"
          @change="toggleAll"
        />
        <span
          >{{ results.length }}
          {{ results.length === 1 ? "task" : "tasks" }}</span
        >
      </div>
      <ul class="catalog-results">
        <li v-for="row in results" :key="row.task.id" class="catalog-row">
          <input
            type="checkbox"
            :aria-label="'Select ' + row.task.title"
            :checked="selected.has(row.task.id)"
            :disabled="
              changing ||
              loading ||
              (selected.size >= 500 && !selected.has(row.task.id))
            "
            @change="selectTask(row.task.id, $event)"
          />
          <div class="catalog-task-title">
            <button
              type="button"
              class="catalog-task-name"
              @click="currentTask = row"
            >
              {{ row.task.title }}
            </button>
            <button
              type="button"
              class="catalog-list-link"
              @click="emit('open-list', row.task.listId)"
            >
              {{ row.listName }}
            </button>
            <span v-if="row.parentTitle" class="catalog-parent"
              >Subtask of {{ row.parentTitle }}</span
            >
          </div>
          <span class="catalog-status"
            ><span
              class="status-dot"
              :data-category="row.status.category"
            ></span
            >{{ row.status.name }}</span
          >
          <span class="catalog-priority">{{
            priorities.find(({ value }) => value === row.task.priority)?.label
          }}</span>
          <time v-if="row.task.dueDate" :datetime="row.task.dueDate">{{
            formatTaskDate(row.task.dueDate, preferences.dateFormat)
          }}</time>
          <span v-else aria-label="No due date">—</span>
        </li>
      </ul>
    </template>
  </section>
</template>
