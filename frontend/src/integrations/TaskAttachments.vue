<script setup lang="ts">
import { ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Download, Paperclip, Trash2 } from "lucide-vue-next";
import type { Attachment } from "./types";

const props = defineProps<{ taskId: number }>();
const emit = defineEmits<{ changed: [] }>();
const files = shallowRef<Attachment[]>();
const selected = shallowRef<Attachment>();
const busy = ref(false);
const error = ref("");
const notice = ref("");

function fileSize(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.ceil(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

async function run(action: () => Promise<void>) {
  if (busy.value) return;
  busy.value = true;
  error.value = "";
  notice.value = "";
  try {
    await action();
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
function load() {
  void run(async () => {
    files.value = await invoke<Attachment[]>("get_attachments", {
      taskId: props.taskId,
    });
  });
}
function attach() {
  void run(async () => {
    const result = await invoke<Attachment[] | null>("attach_file", {
      taskId: props.taskId,
    });
    if (result) {
      files.value = result;
      notice.value = "File attached.";
      emit("changed");
    }
  });
}
function save(file: Attachment) {
  void run(async () => {
    if (
      await invoke<boolean>("save_attachment", {
        taskId: props.taskId,
        attachmentId: file.id,
      })
    )
      notice.value = "Copy saved.";
  });
}
function remove() {
  const file = selected.value;
  if (!file) return;
  void run(async () => {
    files.value = await invoke<Attachment[]>("remove_attachment", {
      taskId: props.taskId,
      attachmentId: file.id,
    });
    selected.value = undefined;
    notice.value = "Attachment removed.";
    emit("changed");
  });
}
</script>

<template>
  <details
    class="task-detail-section advanced-section"
    @toggle="($event.target as HTMLDetailsElement).open && load()"
  >
    <summary>
      Attachments <span v-if="files?.length">{{ files.length }}</span>
    </summary>
    <p v-if="error" class="project-error" role="alert">
      {{ error }}
      <button type="button" :disabled="busy" @click="load">Refresh</button>
    </p>
    <p v-if="notice" role="status">{{ notice }}</p>
    <ul v-if="files?.length" class="advanced-records">
      <li v-for="file in files" :key="file.id">
        <span
          >{{ file.name }} <small>{{ fileSize(file.bytes) }}</small></span
        >
        <div class="advanced-actions">
          <button
            type="button"
            class="icon-button"
            :aria-label="'Save a copy of ' + file.name"
            title="Save a copy"
            :disabled="busy"
            @click="save(file)"
          >
            <Download />
          </button>
          <button
            type="button"
            class="icon-button"
            :aria-label="'Remove ' + file.name"
            title="Remove attachment"
            :disabled="busy"
            @click="selected = file"
          >
            <Trash2 />
          </button>
        </div>
      </li>
    </ul>
    <div v-if="selected" class="advanced-confirm">
      <p>Remove “{{ selected.name }}” from this task?</p>
      <div class="advanced-actions">
        <button
          type="button"
          class="project-button"
          :disabled="busy"
          @click="remove"
        >
          Remove attachment
        </button>
        <button type="button" :disabled="busy" @click="selected = undefined">
          Cancel
        </button>
      </div>
    </div>
    <button
      type="button"
      class="project-button"
      :disabled="busy"
      @click="attach"
    >
      <Paperclip /> Attach file
    </button>
    <p class="advanced-help">Up to 25 MB per attachment.</p>
  </details>
</template>
