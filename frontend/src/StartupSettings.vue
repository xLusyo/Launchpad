<script setup lang="ts">
import { onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";

const enabled = ref<boolean | null>(null);
const busy = ref(false);
const error = ref("");

async function load() {
  busy.value = true;
  error.value = "";
  try {
    enabled.value = await invoke<boolean>("get_auto_start");
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}

async function save() {
  const requested = enabled.value;
  if (requested === null) return;
  busy.value = true;
  error.value = "";
  try {
    await invoke("set_auto_start", { enabled: requested });
  } catch (failure) {
    enabled.value = !requested;
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}

onMounted(load);
</script>

<template>
  <section class="mt-8">
    <h2>Startup</h2>
    <label>
      Launch at sign-in
      <input
        v-model="enabled"
        type="checkbox"
        :disabled="busy || enabled === null"
        @change="save"
      />
    </label>
    <p v-if="error" role="alert">{{ error }}</p>
    <button v-if="error && enabled === null" type="button" @click="load">
      Retry
    </button>
  </section>
</template>
