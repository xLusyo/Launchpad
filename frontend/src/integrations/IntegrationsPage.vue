<script setup lang="ts">
import { computed, onMounted, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { CalendarDays, Download, Upload } from "lucide-vue-next";
import { buildTree, type Organization } from "../projects/organization";
import "./integrations.css";

const organization = shallowRef<Organization>();
const selected = ref<number | null>(null);
const busy = ref(false);
const error = ref("");
const notice = ref("");
const lists = computed(() => {
  const tree = buildTree(organization.value?.items ?? []);
  return tree.active
    .filter(({ kind }) => kind === "list")
    .map(({ id }) => ({
      id,
      name: tree
        .lineage(id)
        .map(({ name }) => name)
        .join(" / "),
    }));
});
onMounted(async () => {
  try {
    organization.value = await invoke<Organization>("get_organization");
  } catch (failure) {
    error.value = String(failure);
  }
});

async function transfer(kind: "import" | "contacts" | "calendar") {
  busy.value = true;
  error.value = "";
  notice.value = "";
  try {
    if (kind === "import") {
      const result = await invoke<{ imported: number; skipped: number } | null>(
        "import_contacts_csv",
      );
      if (result)
        notice.value = `Imported ${result.imported} contacts. Skipped ${result.skipped} existing contacts.`;
    } else {
      const result = await invoke<{ records: number } | null>(
        kind === "contacts" ? "export_contacts_csv" : "export_project_calendar",
        kind === "calendar" ? { listId: selected.value } : undefined,
      );
      if (result)
        notice.value =
          kind === "contacts"
            ? `Exported ${result.records} contacts.`
            : `Exported ${result.records} calendar entries.`;
    }
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <section class="integration-workspace" aria-labelledby="integrations-title">
    <h1 id="integrations-title">Integrations</h1>
    <p v-if="notice" role="status" class="integration-panel">{{ notice }}</p>
    <p v-if="error" role="alert" class="project-error">{{ error }}</p>
    <section class="integration-panel">
      <h2>CRM contact transfer</h2>
      <p>
        Import a CSV with a <code>name</code> column. Supported optional columns
        are <code>email</code>, <code>phone</code>, and <code>company</code>.
      </p>
      <div class="integration-actions">
        <button
          type="button"
          class="primary"
          :disabled="busy"
          @click="transfer('import')"
        >
          <Upload /> Import CSV
        </button>
        <button
          type="button"
          class="project-button"
          :disabled="busy"
          @click="transfer('contacts')"
        >
          <Download /> Export contacts CSV
        </button>
      </div>
    </section>
    <section class="integration-panel">
      <h2>Calendar export</h2>
      <p>
        Save dated tasks as all-day events in an iCalendar file you can import
        into a calendar app.
      </p>
      <label
        >Project scope
        <select v-model="selected" :disabled="busy">
          <option :value="null">All active Lists</option>
          <option v-for="list in lists" :key="list.id" :value="list.id">
            {{ list.name }}
          </option>
        </select>
      </label>
      <button
        type="button"
        class="project-button integration-add"
        :disabled="busy"
        @click="transfer('calendar')"
      >
        <CalendarDays /> Export calendar (.ics)
      </button>
    </section>
  </section>
</template>
