<script setup lang="ts">
import { computed, ref, shallowRef } from "vue";

const description = defineModel<string>({ required: true });
const preview = ref(false);
const render = shallowRef<typeof import("./markdown").renderDescription>();
const error = ref("");
const rendered = computed(() =>
  preview.value ? render.value?.(description.value) : "",
);

async function showPreview() {
  preview.value = true;
  if (render.value) return;
  error.value = "";
  try {
    render.value = (await import("./markdown")).renderDescription;
  } catch {
    error.value = "The Markdown preview could not load.";
  }
}
</script>

<template>
  <div class="task-field task-field-wide">
    <div class="description-controls">
      <label class="description-label" for="task-description"
        >Description</label
      >
      <div
        class="advanced-actions"
        role="group"
        aria-label="Markdown description"
      >
        <button type="button" :aria-pressed="!preview" @click="preview = false">
          Edit
        </button>
        <button type="button" :aria-pressed="preview" @click="showPreview">
          Preview
        </button>
      </div>
    </div>
    <div
      v-if="preview && rendered"
      class="description-preview"
      aria-label="Markdown preview"
      v-html="rendered"
    />
    <p v-else-if="preview && error" role="alert" class="description-preview">
      {{ error }}
    </p>
    <p v-else-if="preview" class="description-preview">
      {{ render ? "No description." : "Loading preview…" }}
    </p>
    <textarea
      v-else
      id="task-description"
      v-model="description"
      rows="4"
      maxlength="20000"
    />
  </div>
</template>
