<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { X } from "lucide-vue-next";
import type { ApplyTaskChange } from "../tasks/tasks";
import type { TaskTemplate } from "./advanced";

const props = defineProps<{
  busy: boolean;
  error: string;
  apply: ApplyTaskChange;
}>();
const emit = defineEmits<{ close: [] }>();
const dialog = ref<HTMLDialogElement>();
const templates = ref<TaskTemplate[]>([]);
const chosen = ref<number | null>(null);
const taskTitle = ref("");
const loading = ref(false);
const confirming = ref(false);
const failure = ref("");
const selected = computed(() =>
  templates.value.find(({ id }) => id === chosen.value),
);

async function load() {
  loading.value = true;
  failure.value = "";
  try {
    templates.value = await invoke<TaskTemplate[]>("get_task_templates");
  } catch (error) {
    failure.value = String(error);
  } finally {
    loading.value = false;
  }
}
onMounted(() => {
  dialog.value?.showModal();
  void load();
});
onBeforeUnmount(() => dialog.value?.close());

async function create() {
  if (
    chosen.value !== null &&
    (await props.apply({
      action: "use_template",
      templateId: chosen.value,
      title: taskTitle.value.trim() || null,
    }))
  )
    emit("close");
}

async function remove() {
  if (chosen.value === null) return;
  loading.value = true;
  failure.value = "";
  try {
    templates.value = await invoke<TaskTemplate[]>("change_task_templates", {
      update: { action: "remove", templateId: chosen.value },
    });
    confirming.value = false;
    chosen.value = null;
  } catch (error) {
    failure.value = String(error);
  } finally {
    loading.value = false;
  }
}
</script>

<template>
  <dialog
    ref="dialog"
    class="task-move-dialog"
    aria-labelledby="task-template-title"
    @cancel.prevent="!busy && emit('close')"
  >
    <header>
      <h2 id="task-template-title">Task templates</h2>
      <button
        type="button"
        class="icon-button"
        aria-label="Close templates"
        :disabled="busy"
        @click="emit('close')"
      >
        <X />
      </button>
    </header>
    <p v-if="error || failure" class="project-error" role="alert">
      {{ error || failure }}
    </p>
    <p v-if="loading && !templates.length" role="status">Loading templates…</p>
    <p v-else-if="!templates.length">
      Open a task and choose <strong>Task template</strong> to save one.
    </p>
    <form v-else @submit.prevent="create">
      <fieldset :disabled="busy || loading">
        <label
          >Template
          <select v-model="chosen" required @change="confirming = false">
            <option :value="null" disabled>Choose a template</option>
            <option
              v-for="template in templates"
              :key="template.id"
              :value="template.id"
            >
              {{ template.name }}
            </option>
          </select>
        </label>
        <label
          >Task title
          <input
            v-model="taskTitle"
            :placeholder="selected?.title"
            maxlength="200"
        /></label>
        <div class="project-actions">
          <button
            type="button"
            :disabled="!selected"
            @click="confirming = true"
          >
            Delete template
          </button>
          <button class="primary" :disabled="!selected">Create task</button>
        </div>
      </fieldset>
    </form>
    <div v-if="confirming && selected" class="advanced-confirm">
      <p>Delete the template “{{ selected.name }}”?</p>
      <div class="advanced-actions">
        <button
          type="button"
          class="project-button"
          :disabled="busy || loading"
          @click="remove"
        >
          Delete template
        </button>
        <button type="button" @click="confirming = false">Cancel</button>
      </div>
    </div>
  </dialog>
</template>
