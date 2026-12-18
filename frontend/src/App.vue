<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { House, Settings, Globe2, ArrowRight, Layers } from "lucide-vue-next";
import { calendar, clock, systemZone, type Preferences } from "./time";
import PreferencesForm from "./PreferencesForm.vue";
import ProjectWorkspace from "./projects/ProjectWorkspace.vue";
const saved = ref<Preferences>();
const error = ref("");
const page = ref<"home" | "projects" | "settings">("home");
const now = ref(new Date());
const detected = ref(systemZone());
const zone = computed(() => saved.value?.timezone ?? detected.value);
const timer = setInterval(() => {
  now.value = new Date();
  detected.value = systemZone();
}, 10000);
onUnmounted(() => clearInterval(timer));
async function load() {
  error.value = "";
  try {
    saved.value = await invoke<Preferences>("get_settings");
  } catch (e) {
    error.value = String(e);
  }
}
onMounted(load);
</script>
<template>
  <div class="shell" :data-theme="saved?.theme ?? 'system'">
    <aside class="flex flex-col gap-2">
      <strong class="flex items-center gap-3 mb-10"
        ><span class="brand">Λ</span> All in One</strong
      >
      <small>Workspace</small>
      <button :class="{ active: page === 'home' }" @click="page = 'home'">
        <House />Home
      </button>
      <button
        :class="{ active: page === 'projects' }"
        @click="page = 'projects'"
      >
        <Layers />Projects
      </button>
      <button
        :class="{ active: page === 'settings' }"
        @click="page = 'settings'"
      >
        <Settings />Settings
      </button>
    </aside>
    <main :class="{ 'projects-main': page === 'projects' && saved }">
      <div v-if="error" role="alert">
        {{ error }}<button @click="load">Retry</button>
      </div>
      <template v-else-if="saved">
        <PreferencesForm
          v-if="page === 'settings'"
          :saved="saved"
          :now="now"
          @saved="saved = $event"
        />
        <KeepAlive>
          <ProjectWorkspace v-if="page === 'projects'" />
        </KeepAlive>
        <section v-if="page === 'home'">
          <small>Personal workspace</small>
          <h1>Home</h1>
          <div class="hero">
            <div class="flex items-center gap-2"><Globe2 />{{ zone }}</div>
            <div class="text-6xl tracking-tight my-4 tabular-nums">
              {{ clock(now, zone, saved.timeFormat) }}
            </div>
            {{ calendar(now, zone, saved.dateFormat) }}
          </div>
          <button class="mt-4" @click="page = 'settings'">
            Edit display preferences <ArrowRight />
          </button>
        </section>
      </template>
      <p v-else>Loading preferences…</p>
    </main>
  </div>
</template>
