<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { BookmarkPlus } from "lucide-vue-next";
import { viewFilters, type Filters, type SavedView } from "./catalog";

const props = defineProps<{ filters: Filters }>();
const emit = defineEmits<{ load: [Filters] }>();
const views = ref<SavedView[]>([]);
const chosen = ref<number>();
const name = ref("");
const error = ref("");
const busy = ref(false);
const editing = ref(false);
const removing = ref(false);
const selected = computed(() =>
  views.value.find(({ id }) => id === chosen.value),
);

async function load() {
  busy.value = true;
  error.value = "";
  try {
    views.value = await invoke<SavedView[]>("get_saved_views");
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
onMounted(load);

function selectView() {
  editing.value = false;
  removing.value = false;
  if (selected.value) emit("load", viewFilters(selected.value));
}

async function save() {
  busy.value = true;
  error.value = "";
  try {
    const id = chosen.value;
    const savedName = name.value.trim();
    views.value = await invoke<SavedView[]>("change_saved_views", {
      update: { action: "save", id, name: savedName, filters: props.filters },
    });
    chosen.value =
      id ?? views.value.find((view) => view.name === savedName)?.id;
    editing.value = false;
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}

async function remove() {
  if (chosen.value === undefined) return;
  busy.value = true;
  error.value = "";
  try {
    views.value = await invoke<SavedView[]>("change_saved_views", {
      update: { action: "remove", id: chosen.value },
    });
    chosen.value = undefined;
    removing.value = false;
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}

function edit(view?: SavedView) {
  chosen.value = view?.id;
  name.value = view?.name ?? "";
  removing.value = false;
  editing.value = true;
}
</script>

<template>
  <div class="saved-views">
    <div class="catalog-actions">
      <select
        v-model="chosen"
        aria-label="Saved views"
        :disabled="busy"
        @change="selectView"
      >
        <option :value="undefined">Saved views</option>
        <option v-for="view in views" :key="view.id" :value="view.id">
          {{ view.name }}
        </option>
      </select>
      <button
        type="button"
        class="project-button"
        :disabled="busy"
        @click="edit()"
      >
        <BookmarkPlus /> Save current view
      </button>
      <button
        v-if="selected"
        type="button"
        class="project-button"
        :disabled="busy"
        @click="edit(selected)"
      >
        Update view
      </button>
      <button
        v-if="selected"
        type="button"
        :disabled="busy"
        @click="
          removing = true;
          editing = false;
        "
      >
        Delete view
      </button>
    </div>
    <p v-if="error" class="project-error" role="alert">{{ error }}</p>
    <form
      v-if="editing"
      class="catalog-actions catalog-inline-form"
      @submit.prevent="save"
    >
      <input
        v-model="name"
        maxlength="80"
        placeholder="View name"
        aria-label="Saved view name"
        required
        :disabled="busy"
      />
      <button class="primary" :disabled="busy || !name.trim()">
        Save view
      </button>
      <button type="button" :disabled="busy" @click="editing = false">
        Cancel
      </button>
    </form>
    <div
      v-if="removing && selected"
      class="catalog-actions catalog-inline-form"
    >
      <span>Delete “{{ selected.name }}”?</span>
      <button class="project-button" :disabled="busy" @click="remove">
        Delete saved view
      </button>
      <button :disabled="busy" @click="removing = false">Cancel</button>
    </div>
  </div>
</template>
