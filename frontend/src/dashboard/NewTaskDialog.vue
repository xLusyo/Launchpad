<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { X } from "lucide-vue-next";
import TaskQuickAdd from "../projects/tasks/TaskQuickAdd.vue";
import type { TaskChange } from "../projects/tasks/tasks";
import type { Item, ProjectNavigation } from "../projects/organization";

const props = defineProps<{
  lists: Pick<Item, "id" | "name">[];
  spaces: Item[];
}>();
const emit = defineEmits<{
  close: [];
  created: [listId: number];
  navigate: [request: ProjectNavigation];
}>();
const listId = ref(props.lists[0]?.id);
const spaceId = ref(props.spaces[0]?.id);
const dialog = ref<HTMLDialogElement>();
const busy = ref(false);
const error = ref("");
onMounted(() => {
  dialog.value?.showModal();
  dialog.value?.querySelector("input")?.focus();
});
onBeforeUnmount(() => dialog.value?.close());

async function create(change: TaskChange) {
  if (busy.value || !listId.value) return false;
  busy.value = true;
  error.value = "";
  try {
    await invoke("change_tasks", { listId: listId.value, change });
    emit("created", listId.value);
    return true;
  } catch (failure) {
    error.value = String(failure);
    return false;
  } finally {
    busy.value = false;
  }
}
</script>
<template>
  <dialog
    ref="dialog"
    aria-labelledby="new-task-title"
    @cancel.prevent="!busy && emit('close')"
  >
    <header>
      <h2 id="new-task-title">New task</h2>
      <button
        class="icon-button"
        aria-label="Close"
        :disabled="busy"
        @click="emit('close')"
      >
        <X />
      </button>
    </header>
    <p v-if="error" role="alert">{{ error }}</p>
    <template v-if="lists.length">
      <label
        >List<select v-model="listId" :disabled="busy">
          <option v-for="list in lists" :key="list.id" :value="list.id">
            {{ list.name }}
          </option>
        </select></label
      >
      <TaskQuickAdd :busy="busy" :apply="create" />
    </template>
    <template v-else-if="spaces.length">
      <p>Tasks belong to lists. Choose a space for your first list.</p>
      <label
        >Space<select v-model="spaceId">
          <option v-for="space in spaces" :key="space.id" :value="space.id">
            {{ space.name }}
          </option>
        </select></label
      >
      <button
        class="primary"
        @click="emit('navigate', { target: 'new-list', spaceId })"
      >
        Create a list
      </button>
    </template>
    <template v-else>
      <p>Create a space, then add a list to hold your tasks.</p>
      <button
        class="primary"
        @click="emit('navigate', { target: 'new-space' })"
      >
        Create a space
      </button>
    </template>
  </dialog>
</template>
<style scoped>
dialog {
  width: min(440px, 92vw);
  margin: auto;
  background: var(--paper);
  color: var(--ink);
  padding: 20px;
  border-radius: 14px;
  box-shadow: 0 16px 50px #10182124;
}
dialog::backdrop {
  background: #10182144;
}
header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 10px;
}
h2 {
  margin: 0;
}
label {
  border: none;
  gap: 8px;
}
select {
  width: 80%;
}
.primary,
.task-quick-add {
  margin: 10px 0 0;
}
</style>
