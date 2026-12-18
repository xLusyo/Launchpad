<script setup lang="ts">
import { ref } from "vue";
import { Search, SlidersHorizontal } from "lucide-vue-next";
import type { Item } from "../organization";
import { priorities } from "../tasks/tasks";
import {
  statusCategories,
  type Filters,
  type TaskCatalogData,
} from "./catalog";

const filters = defineModel<Filters>({ required: true });
defineProps<{
  lists: Pick<Item, "id" | "name">[];
  tags: TaskCatalogData["tags"];
  showDeadline: boolean;
}>();
const emit = defineEmits<{ reset: [] }>();
const search = ref<HTMLInputElement>();
defineExpose({ focusSearch: () => search.value?.focus() });
</script>

<template>
  <div class="catalog-controls">
    <div class="catalog-search">
      <Search aria-hidden="true" />
      <input
        ref="search"
        v-model="filters.search"
        aria-label="Search tasks"
        placeholder="Search tasks by title, description, or tag"
        maxlength="200"
      />
    </div>
    <details
      class="catalog-filters"
      :open="filters.listId !== null || undefined"
    >
      <summary>
        <SlidersHorizontal aria-hidden="true" /> Filters and sort
      </summary>
      <div class="catalog-filter-fields">
        <label
          >List
          <select v-model="filters.listId">
            <option :value="null">All Lists</option>
            <option
              v-if="
                filters.listId !== null &&
                !lists.some(({ id }) => id === filters.listId)
              "
              :value="filters.listId"
            >
              Unavailable List
            </option>
            <option v-for="list in lists" :key="list.id" :value="list.id">
              {{ list.name }}
            </option>
          </select>
        </label>
        <label
          >Status category
          <select v-model="filters.category">
            <option :value="null">All categories</option>
            <option
              v-for="status in statusCategories"
              :key="status.value"
              :value="status.value"
            >
              {{ status.label }}
            </option>
          </select>
        </label>
        <label
          >Priority
          <select v-model="filters.priority">
            <option :value="null">All priorities</option>
            <option
              v-for="priority in priorities"
              :key="priority.value"
              :value="priority.value"
            >
              {{ priority.label }}
            </option>
          </select>
        </label>
        <label
          >Tag
          <select v-model="filters.tagId">
            <option :value="null">All tags</option>
            <option v-for="tag in tags" :key="tag.id" :value="tag.id">
              {{ tag.name }}
            </option>
          </select>
        </label>
        <label v-if="showDeadline"
          >Due date
          <select v-model="filters.deadline">
            <option :value="null">All dates</option>
            <option value="today">Today</option>
            <option value="overdue">Before today</option>
            <option value="upcoming">Next 7 days</option>
            <option value="unscheduled">No due date</option>
          </select>
        </label>
        <label
          >Sort by
          <select v-model="filters.sort">
            <option value="due">Due soonest</option>
            <option value="priority">Highest priority</option>
            <option value="title">Title A–Z</option>
            <option value="updated">Recently updated</option>
          </select>
        </label>
      </div>
      <button type="button" @click="emit('reset')">Clear filters</button>
    </details>
  </div>
</template>
