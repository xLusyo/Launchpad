<script setup lang="ts">
import { ref, watch } from "vue";
import type { AdvancedChange, FieldValue } from "./advanced";

const props = defineProps<{
  field: FieldValue;
  busy: boolean;
  apply: (update: AdvancedChange) => Promise<boolean>;
}>();
const value = ref(props.field.value ?? "");
watch(
  () => props.field.value,
  (saved) => {
    value.value = saved ?? "";
  },
);
async function save() {
  if (
    await props.apply({
      action: "set_field",
      fieldId: props.field.id,
      value: value.value || null,
    })
  ) {
    value.value = value.value.trim();
  }
}
</script>

<template>
  <form class="task-entry-form advanced-field-value" @submit.prevent="save">
    <label class="task-field">
      {{ field.name }}
      <select v-if="field.kind === 'checkbox'" v-model="value" :disabled="busy">
        <option value="">Unset</option>
        <option value="true">Yes</option>
        <option value="false">No</option>
      </select>
      <input
        v-else-if="field.kind === 'date'"
        v-model="value"
        type="date"
        min="0001-01-01"
        max="9999-12-31"
        :disabled="busy"
      />
      <input
        v-else-if="field.kind === 'number'"
        :value="value"
        type="number"
        step="any"
        :disabled="busy"
        @input="value = ($event.target as HTMLInputElement).value"
      />
      <input v-else v-model="value" maxlength="1000" :disabled="busy" />
    </label>
    <button
      type="submit"
      class="project-button"
      :disabled="busy || value === (field.value ?? '')"
    >
      Save value
    </button>
  </form>
</template>
