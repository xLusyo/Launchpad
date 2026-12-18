<script setup lang="ts">
import { computed, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Plus, X } from "lucide-vue-next";
import type { TaskCatalogData } from "../catalog/catalog";
import type { Organization } from "../organization";
import { buildTree } from "../organization";
import type { AdvancedChange, Dependency } from "./advanced";

const props = defineProps<{
  taskId: number;
  dependencies: Dependency[];
  busy: boolean;
  apply: (update: AdvancedChange) => Promise<boolean>;
}>();
const candidates =
  shallowRef<{ id: number; title: string; listName: string }[]>();
const loading = ref(false);
const error = ref("");
const search = ref("");
const selected = ref<number | null>(null);
const hasBlockers = computed(() =>
  props.dependencies.some(({ active, resolved }) => active && !resolved),
);
const available = computed(() => {
  const used = new Set(props.dependencies.map(({ id }) => id));
  const keyword = search.value.trim().toLowerCase();
  return (
    candidates.value
      ?.filter(
        ({ id, title, listName }) =>
          id !== props.taskId &&
          !used.has(id) &&
          `${title} ${listName}`.toLowerCase().includes(keyword),
      )
      .slice(0, 75) ?? []
  );
});

async function load() {
  if (loading.value) return;
  loading.value = true;
  error.value = "";
  try {
    const [catalog, organization] = await Promise.all([
      invoke<TaskCatalogData>("get_task_catalog"),
      invoke<Organization>("get_organization"),
    ]);
    const tree = buildTree(organization.items);
    const names = new Map(
      tree.active
        .filter(({ kind }) => kind === "list")
        .map(({ id }) => [
          id,
          tree
            .lineage(id)
            .map(({ name }) => name)
            .join(" / "),
        ]),
    );
    candidates.value = catalog.tasks.map(({ id, title, listId }) => ({
      id,
      title,
      listName: names.get(listId) ?? "",
    }));
  } catch (failure) {
    error.value = String(failure);
  } finally {
    loading.value = false;
  }
}

async function add() {
  if (
    selected.value !== null &&
    (await props.apply({
      action: "add_dependency",
      prerequisiteId: selected.value,
    }))
  ) {
    selected.value = null;
    search.value = "";
  }
}
</script>

<template>
  <details
    class="task-detail-section advanced-section"
    @toggle="($event.target as HTMLDetailsElement).open && load()"
  >
    <summary>Prerequisites <span v-if="hasBlockers">Blocked</span></summary>
    <ul v-if="dependencies.length" class="advanced-records">
      <li v-for="dependency in dependencies" :key="dependency.id">
        <span
          >{{ dependency.title }}
          <small>{{
            !dependency.active
              ? "Archived"
              : dependency.resolved
                ? "Done"
                : "Waiting"
          }}</small></span
        >
        <button
          type="button"
          class="icon-button"
          :aria-label="'Remove prerequisite ' + dependency.title"
          :disabled="busy"
          @click="
            apply({
              action: 'remove_dependency',
              prerequisiteId: dependency.id,
            })
          "
        >
          <X />
        </button>
      </li>
    </ul>
    <p v-if="error" class="project-error" role="alert">
      {{ error }} <button type="button" @click="load">Retry</button>
    </p>
    <form class="advanced-fields" @submit.prevent="add">
      <label class="task-field"
        >Find a prerequisite
        <input
          v-model="search"
          type="search"
          :disabled="loading || busy"
          @input="selected = null"
      /></label>
      <label class="task-field"
        >Task
        <select
          v-model="selected"
          :disabled="loading || busy || !available.length"
        >
          <option :value="null">
            {{
              available.length
                ? "Choose a task"
                : loading
                  ? "Loading tasks…"
                  : "No matching tasks"
            }}
          </option>
          <option
            v-for="candidate in available"
            :key="candidate.id"
            :value="candidate.id"
          >
            {{ candidate.title }} · {{ candidate.listName }}
          </option>
        </select>
      </label>
      <button class="project-button" :disabled="busy || selected === null">
        <Plus /> Add prerequisite
      </button>
    </form>
  </details>
</template>
