<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { Pencil, Plus, Trash2, X } from "lucide-vue-next";
import type { Status } from "../projects/organization";
import { priorities } from "../projects/tasks/tasks";
import type { Rule } from "./types";

const props = defineProps<{ listId: number; statuses: Status[] }>();
const emit = defineEmits<{ close: [] }>();
type Draft = Omit<Rule, "id"> & { id: number | null };
const dialog = ref<HTMLDialogElement>();
const rules = shallowRef<Rule[]>();
const draft = ref<Draft>();
const removing = shallowRef<Rule>();
const busy = ref(false);
const error = ref("");
const valid = computed(
  () =>
    draft.value &&
    draft.value.name.trim() &&
    draft.value.actionValue.trim() &&
    (draft.value.trigger === "created" || draft.value.statusId !== null),
);

async function load() {
  busy.value = true;
  error.value = "";
  try {
    rules.value = await invoke<Rule[]>("get_automation_rules", {
      listId: props.listId,
    });
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
onMounted(() => {
  dialog.value?.showModal();
  void load();
});
onBeforeUnmount(() => dialog.value?.close());

function edit(rule?: Rule) {
  removing.value = undefined;
  error.value = "";
  draft.value = rule
    ? { ...rule }
    : {
        id: null,
        name: "",
        enabled: true,
        trigger: "created",
        statusId: null,
        action: "priority",
        actionValue: "normal",
      };
}
async function change(
  update: { action: "save"; rule: Draft } | { action: "remove"; id: number },
) {
  busy.value = true;
  error.value = "";
  try {
    rules.value = await invoke<Rule[]>("change_automation_rules", {
      listId: props.listId,
      update,
    });
    draft.value = undefined;
    removing.value = undefined;
  } catch (failure) {
    error.value = String(failure);
  } finally {
    busy.value = false;
  }
}
function save(rule: Draft) {
  return change({
    action: "save",
    rule: {
      ...rule,
      statusId: rule.trigger === "created" ? null : rule.statusId,
    },
  });
}
function describe(rule: Rule) {
  const when =
    rule.trigger === "created"
      ? "Task created"
      : "Enters " +
        (props.statuses.find(({ id }) => id === rule.statusId)?.name ??
          "status");
  const then =
    rule.action === "priority"
      ? "Set priority to " + rule.actionValue
      : rule.action === "tag"
        ? "Add tag “" + rule.actionValue + "”"
        : "Create Inbox alert";
  return when + " · " + then;
}
</script>

<template>
  <dialog
    ref="dialog"
    class="task-move-dialog integration-dialog"
    aria-labelledby="automation-title"
    @cancel.prevent="!busy && emit('close')"
  >
    <header>
      <h2 id="automation-title">List automations</h2>
      <button
        type="button"
        class="icon-button"
        aria-label="Close automations"
        :disabled="busy"
        @click="emit('close')"
      >
        <X />
      </button>
    </header>
    <p v-if="error" class="project-error" role="alert">
      {{ error }}
      <button v-if="!rules" :disabled="busy" @click="load">Retry</button>
    </p>
    <p v-if="busy && !rules" role="status">Loading rules…</p>
    <template v-if="rules">
      <p v-if="!rules.length" class="project-empty">No rules for this List.</p>
      <ul v-else class="project-items integration-records">
        <li v-for="rule in rules" :key="rule.id" class="integration-heading">
          <div>
            <strong>{{ rule.name }}</strong>
            <p>{{ describe(rule) }}</p>
          </div>
          <div class="integration-actions">
            <button
              type="button"
              class="project-button"
              :aria-label="(rule.enabled ? 'Disable ' : 'Enable ') + rule.name"
              :disabled="busy"
              @click="save({ ...rule, enabled: !rule.enabled })"
            >
              {{ rule.enabled ? "Enabled" : "Paused" }}
            </button>
            <button
              type="button"
              class="icon-button"
              :aria-label="'Edit ' + rule.name"
              :disabled="busy"
              @click="edit(rule)"
            >
              <Pencil />
            </button>
            <button
              type="button"
              class="icon-button"
              :aria-label="'Remove ' + rule.name"
              :disabled="busy"
              @click="
                removing = rule;
                draft = undefined;
              "
            >
              <Trash2 />
            </button>
          </div>
        </li>
      </ul>
      <form
        v-if="draft"
        class="integration-rule-form"
        @submit.prevent="save(draft)"
      >
        <fieldset :disabled="busy">
          <legend>{{ draft.id === null ? "New rule" : "Edit rule" }}</legend>
          <label
            >Name <input v-model="draft.name" maxlength="80" required
          /></label>
          <label
            >When
            <select v-model="draft.trigger" @change="draft.statusId = null">
              <option value="created">Task is created</option>
              <option value="status_entered">Task enters a status</option>
            </select>
          </label>
          <label v-if="draft.trigger === 'status_entered'"
            >Status
            <select v-model="draft.statusId" required>
              <option :value="null" disabled>Choose status</option>
              <option
                v-for="status in statuses"
                :key="status.id"
                :value="status.id"
              >
                {{ status.name }}
              </option>
            </select>
          </label>
          <label
            >Then
            <select
              v-model="draft.action"
              @change="
                draft.actionValue = draft.action === 'priority' ? 'normal' : ''
              "
            >
              <option value="priority">Set priority</option>
              <option value="tag">Add a tag</option>
              <option value="inbox">Create Inbox alert</option>
            </select>
          </label>
          <label v-if="draft.action === 'priority'"
            >Priority
            <select v-model="draft.actionValue">
              <option
                v-for="priority in priorities"
                :key="priority.value"
                :value="priority.value"
              >
                {{ priority.label }}
              </option>
            </select>
          </label>
          <label v-else
            >{{ draft.action === "tag" ? "Tag" : "Alert message" }}
            <input
              v-model="draft.actionValue"
              :maxlength="draft.action === 'tag' ? 40 : 300"
              required
            />
          </label>
          <div class="project-actions">
            <button type="button" @click="draft = undefined">Cancel</button>
            <button class="primary" :disabled="!valid">Save rule</button>
          </div>
        </fieldset>
      </form>
      <div v-else-if="removing" class="advanced-confirm">
        <p>Remove “{{ removing.name }}”?</p>
        <div class="integration-actions">
          <button
            type="button"
            class="project-button"
            :disabled="busy"
            @click="change({ action: 'remove', id: removing.id })"
          >
            Remove rule
          </button>
          <button type="button" :disabled="busy" @click="removing = undefined">
            Cancel
          </button>
        </div>
      </div>
      <button
        v-else
        class="primary integration-add"
        type="button"
        :disabled="busy"
        @click="edit()"
      >
        <Plus /> New rule
      </button>
    </template>
  </dialog>
</template>
