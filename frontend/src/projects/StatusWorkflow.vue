<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { ArrowDown, ArrowUp, Pencil, Plus, Trash2, X } from "lucide-vue-next";
import { statusCategories } from "./catalog/catalog";
import type { Status, StatusChange } from "./organization";

const props = defineProps<{
  statuses: Status[];
  busy: boolean;
  error: string;
  apply: (change: StatusChange) => Promise<boolean>;
}>();
const emit = defineEmits<{ close: [] }>();
const dialog = ref<HTMLDialogElement>();
const editing = ref<number | "new">();
const removing = ref<Status>();
const name = ref("");
const category = ref<Status["category"]>("open");

onMounted(() => dialog.value?.showModal());
onBeforeUnmount(() => dialog.value?.close());

function edit(status?: Status) {
  removing.value = undefined;
  editing.value = status?.id ?? "new";
  name.value = status?.name ?? "";
  category.value = status?.category ?? "open";
}

async function save() {
  if (editing.value === undefined) return;
  const values = { name: name.value, category: category.value };
  const change: StatusChange =
    editing.value === "new"
      ? { action: "add", ...values }
      : { action: "edit", statusId: editing.value, ...values };
  if (await props.apply(change)) editing.value = undefined;
}

async function remove() {
  if (
    removing.value &&
    (await props.apply({ action: "remove", statusId: removing.value.id }))
  ) {
    removing.value = undefined;
  }
}
</script>

<template>
  <dialog
    ref="dialog"
    class="task-move-dialog workflow-dialog"
    aria-labelledby="workflow-title"
    @cancel.prevent="!busy && emit('close')"
  >
    <header>
      <h2 id="workflow-title">List statuses</h2>
      <button
        type="button"
        class="icon-button"
        aria-label="Close statuses"
        :disabled="busy"
        @click="emit('close')"
      >
        <X />
      </button>
    </header>
    <p v-if="error" class="project-error" role="alert">{{ error }}</p>
    <ul class="project-items">
      <li
        v-for="(status, index) in statuses"
        :key="status.id"
        class="workflow-status"
      >
        <span class="status-dot" :data-category="status.category"></span>
        <div class="workflow-name">
          <strong>{{ status.name }}</strong>
          <span>{{
            statusCategories.find(({ value }) => value === status.category)
              ?.label
          }}</span>
        </div>
        <div class="project-actions">
          <button
            type="button"
            class="icon-button"
            :aria-label="'Move ' + status.name + ' up'"
            :disabled="busy || index === 0"
            @click="
              apply({ action: 'move', statusId: status.id, direction: 'up' })
            "
          >
            <ArrowUp />
          </button>
          <button
            type="button"
            class="icon-button"
            :aria-label="'Move ' + status.name + ' down'"
            :disabled="busy || index === statuses.length - 1"
            @click="
              apply({ action: 'move', statusId: status.id, direction: 'down' })
            "
          >
            <ArrowDown />
          </button>
          <button
            type="button"
            class="icon-button"
            :aria-label="'Edit ' + status.name"
            :disabled="busy"
            @click="edit(status)"
          >
            <Pencil />
          </button>
          <button
            type="button"
            class="icon-button"
            :aria-label="'Remove ' + status.name"
            :disabled="busy || statuses.length === 1"
            @click="
              removing = status;
              editing = undefined;
            "
          >
            <Trash2 />
          </button>
        </div>
      </li>
    </ul>
    <form v-if="editing !== undefined" @submit.prevent="save">
      <fieldset :disabled="busy">
        <label>Name <input v-model="name" required maxlength="60" /></label>
        <label
          >Category
          <select v-model="category">
            <option
              v-for="entry in statusCategories"
              :key="entry.value"
              :value="entry.value"
            >
              {{ entry.label }}
            </option>
          </select>
        </label>
        <div class="project-actions">
          <button type="button" @click="editing = undefined">Cancel</button>
          <button class="primary" :disabled="!name.trim()">Save status</button>
        </div>
      </fieldset>
    </form>
    <div v-else-if="removing" class="project-actions workflow-footer">
      <span>Remove “{{ removing.name }}”?</span>
      <button type="button" :disabled="busy" @click="removing = undefined">
        Cancel
      </button>
      <button type="button" class="primary" :disabled="busy" @click="remove">
        Remove status
      </button>
    </div>
    <button
      v-else
      class="primary workflow-footer"
      type="button"
      :disabled="busy"
      @click="edit()"
    >
      <Plus /> Add status
    </button>
  </dialog>
</template>
