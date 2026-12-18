<script setup lang="ts">
import { computed, ref } from "vue";
import { Check, Pencil, Plus, Trash2, X } from "lucide-vue-next";
import type { ApplyTaskChange, ChecklistItem } from "./tasks";

const props = defineProps<{
  taskId: number;
  items: ChecklistItem[];
  busy: boolean;
  apply: ApplyTaskChange;
}>();

const title = ref("");
const editingId = ref<number>();
const editedTitle = ref("");
const checkedCount = computed(
  () => props.items.filter((item) => item.isChecked).length,
);

async function add() {
  if (
    await props.apply({
      action: "add_checklist_item",
      taskId: props.taskId,
      title: title.value,
    })
  ) {
    title.value = "";
  }
}

function startRename(item: ChecklistItem) {
  editingId.value = item.id;
  editedTitle.value = item.title;
}

async function rename(itemId: number) {
  if (
    await props.apply({
      action: "rename_checklist_item",
      taskId: props.taskId,
      itemId,
      title: editedTitle.value,
    })
  ) {
    editingId.value = undefined;
  }
}

function setChecked(item: ChecklistItem, event: Event) {
  const input = event.target as HTMLInputElement;
  const isChecked = input.checked;
  input.checked = item.isChecked;
  void props.apply({
    action: "set_checklist_item",
    taskId: props.taskId,
    itemId: item.id,
    isChecked,
  });
}
</script>

<template>
  <section class="task-detail-section">
    <h3>
      Checklist
      <span v-if="items.length">{{ checkedCount }}/{{ items.length }}</span>
    </h3>
    <ul v-if="items.length" class="task-detail-items">
      <li v-for="item in items" :key="item.id">
        <form
          v-if="editingId === item.id"
          class="task-entry-form"
          @submit.prevent="rename(item.id)"
        >
          <input
            v-model="editedTitle"
            aria-label="Edit checklist item"
            maxlength="200"
            required
            :disabled="busy"
          />
          <button
            type="submit"
            aria-label="Save checklist item"
            :disabled="busy || !editedTitle.trim()"
          >
            <Check />
          </button>
          <button
            type="button"
            aria-label="Cancel checklist edit"
            :disabled="busy"
            @click="editingId = undefined"
          >
            <X />
          </button>
        </form>
        <template v-else>
          <label class="task-check">
            <input
              type="checkbox"
              :checked="item.isChecked"
              :disabled="busy"
              @change="setChecked(item, $event)"
            />
            <span>{{ item.title }}</span>
          </label>
          <button
            type="button"
            class="icon-button"
            :aria-label="'Edit ' + item.title"
            :disabled="busy"
            @click="startRename(item)"
          >
            <Pencil />
          </button>
          <button
            type="button"
            class="icon-button"
            :aria-label="'Remove ' + item.title"
            :disabled="busy"
            @click="
              apply({
                action: 'remove_checklist_item',
                taskId,
                itemId: item.id,
              })
            "
          >
            <Trash2 />
          </button>
        </template>
      </li>
    </ul>
    <form class="task-entry-form" @submit.prevent="add">
      <input
        v-model="title"
        aria-label="New checklist item"
        placeholder="New checklist item"
        maxlength="200"
        required
        :disabled="busy"
      />
      <button class="project-button" :disabled="busy || !title.trim()">
        <Plus /> Add item
      </button>
    </form>
  </section>
</template>
