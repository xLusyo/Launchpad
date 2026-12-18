<script setup lang="ts">
import { nextTick, ref } from "vue";
import { Plus } from "lucide-vue-next";
import type { ApplyTaskChange } from "./tasks";

const props = defineProps<{
  busy: boolean;
  apply: ApplyTaskChange;
  statusId?: number;
  statusName?: string;
}>();

const title = ref("");
const input = ref<HTMLInputElement>();

async function addTask() {
  if (
    await props.apply({
      action: "create",
      title: title.value,
      statusId: props.statusId,
    })
  ) {
    title.value = "";
  }
  await nextTick();
  input.value?.focus();
}
</script>

<template>
  <form class="task-quick-add" @submit.prevent="addTask">
    <input
      ref="input"
      v-model="title"
      :aria-label="statusName ? 'New task in ' + statusName : 'New task title'"
      placeholder="New task title"
      maxlength="200"
      :disabled="busy"
      required
    />
    <button
      class="primary"
      :aria-label="statusName ? 'Add task to ' + statusName : undefined"
      :disabled="busy || !title.trim()"
    >
      <Plus /> <span>Add task</span>
    </button>
  </form>
</template>
