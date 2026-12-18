<script setup lang="ts">
import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Pencil, Plus, Trash2 } from "lucide-vue-next";
import TaskFieldValue from "./TaskFieldValue.vue";
import type {
  AdvancedChange,
  FieldChange,
  FieldKind,
  FieldValue,
} from "./advanced";

const props = defineProps<{
  listId: number;
  fields: FieldValue[];
  busy: boolean;
  apply: (update: AdvancedChange) => Promise<boolean>;
}>();
const emit = defineEmits<{ changed: [] }>();
const editing = ref<number | "new">();
const removing = ref<FieldValue>();
const name = ref("");
const kind = ref<FieldKind>("text");
const saving = ref(false);
const error = ref("");

function edit(field?: FieldValue) {
  editing.value = field?.id ?? "new";
  removing.value = undefined;
  name.value = field?.name ?? "";
  kind.value = field?.kind ?? "text";
  error.value = "";
}

async function change(update: FieldChange) {
  saving.value = true;
  error.value = "";
  try {
    await invoke("change_custom_fields", { listId: props.listId, update });
    editing.value = undefined;
    removing.value = undefined;
    emit("changed");
  } catch (failure) {
    error.value = String(failure);
  } finally {
    saving.value = false;
  }
}

function save() {
  if (editing.value === "new")
    void change({ action: "add", name: name.value, kind: kind.value });
  else if (editing.value !== undefined)
    void change({ action: "rename", name: name.value, fieldId: editing.value });
}
</script>

<template>
  <details class="task-detail-section advanced-section">
    <summary>
      Custom fields <span v-if="fields.length">{{ fields.length }}</span>
    </summary>
    <p v-if="error" class="project-error" role="alert">{{ error }}</p>
    <ul v-if="fields.length" class="advanced-field-list">
      <li v-for="field in fields" :key="field.id">
        <TaskFieldValue :field="field" :busy="busy || saving" :apply="apply" />
        <div class="advanced-actions">
          <button
            type="button"
            class="icon-button"
            :aria-label="'Rename field ' + field.name"
            :disabled="busy || saving"
            @click="edit(field)"
          >
            <Pencil />
          </button>
          <button
            type="button"
            class="icon-button"
            :aria-label="'Remove field ' + field.name"
            :disabled="busy || saving"
            @click="
              removing = field;
              editing = undefined;
            "
          >
            <Trash2 />
          </button>
        </div>
      </li>
    </ul>
    <form
      v-if="editing !== undefined"
      class="advanced-fields"
      @submit.prevent="save"
    >
      <label class="task-field"
        >Field name
        <input
          v-model="name"
          maxlength="60"
          required
          :disabled="saving || busy"
      /></label>
      <label v-if="editing === 'new'" class="task-field"
        >Field type
        <select v-model="kind" :disabled="saving || busy">
          <option value="text">Text</option>
          <option value="number">Number</option>
          <option value="date">Date</option>
          <option value="checkbox">Yes or no</option>
        </select>
      </label>
      <div class="advanced-actions">
        <button class="primary" :disabled="saving || busy || !name.trim()">
          Save field
        </button>
        <button type="button" :disabled="saving" @click="editing = undefined">
          Cancel
        </button>
      </div>
    </form>
    <div v-else-if="removing" class="advanced-confirm">
      <p>
        Remove “{{ removing.name }}” and its values from all tasks in this List?
      </p>
      <div class="advanced-actions">
        <button
          type="button"
          class="project-button"
          :disabled="saving || busy"
          @click="change({ action: 'remove', fieldId: removing.id })"
        >
          Remove field
        </button>
        <button type="button" :disabled="saving" @click="removing = undefined">
          Cancel
        </button>
      </div>
    </div>
    <button
      v-else
      type="button"
      class="project-button"
      :disabled="saving || busy"
      @click="edit()"
    >
      <Plus /> Add field
    </button>
  </details>
</template>
