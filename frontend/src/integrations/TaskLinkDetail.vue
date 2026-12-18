<script setup lang="ts">
import { computed, onMounted, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import type { Preferences } from "../time";
import type { Organization } from "../projects/organization";
import CatalogTaskDetail from "../projects/catalog/CatalogTaskDetail.vue";

const props = defineProps<{
  taskId: number;
  listId: number;
  preferences: Preferences;
  zone: string;
}>();
const emit = defineEmits<{ close: []; changed: [] }>();
const organization = shallowRef<Organization>();
const error = ref("");
const statuses = computed(
  () =>
    organization.value?.statuses.filter(
      ({ listId }) => listId === props.listId,
    ) ?? [],
);

async function load() {
  error.value = "";
  try {
    organization.value = await invoke<Organization>("get_organization");
  } catch (failure) {
    error.value = String(failure);
  }
}
onMounted(load);
</script>

<template>
  <CatalogTaskDetail
    v-if="organization"
    :task-id="taskId"
    :list-id="listId"
    :statuses="statuses"
    :preferences="preferences"
    :zone="zone"
    @close="emit('close')"
    @changed="emit('changed')"
  />
  <p v-else-if="error" class="project-error" role="alert">
    {{ error }} <button @click="load">Retry</button
    ><button @click="emit('close')">Dismiss</button>
  </p>
  <p v-else role="status">Loading task…</p>
</template>
