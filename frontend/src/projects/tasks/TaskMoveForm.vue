<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { X } from "lucide-vue-next";
import type { Status } from "../organization";
import { planCardMove } from "./board";
import type { MoveTask, Task } from "./tasks";

const props = defineProps<{
  task: Task;
  statuses: Status[];
  rootsByStatus: Map<number, Task[]>;
  busy: boolean;
  error: string;
}>();
const emit = defineEmits<{ close: []; move: [change: MoveTask] }>();
const dialog = ref<HTMLDialogElement>();
const statusId = ref(props.task.statusId);
const currentColumn = props.rootsByStatus.get(props.task.statusId) ?? [];
const currentIndex = currentColumn.findIndex(
  (card) => card.id === props.task.id,
);
const beforeTaskId = ref<number | null>(
  currentColumn[currentIndex + 1]?.id ?? null,
);
const destinations = computed(() =>
  (props.rootsByStatus.get(statusId.value) ?? []).filter(
    (card) => card.id !== props.task.id,
  ),
);
const move = computed(() =>
  planCardMove(
    props.task,
    statusId.value,
    beforeTaskId.value,
    props.rootsByStatus,
  ),
);

onMounted(() => dialog.value?.showModal());
onBeforeUnmount(() => dialog.value?.close());
</script>

<template>
  <dialog
    ref="dialog"
    class="task-move-dialog"
    aria-labelledby="task-move-title"
    @cancel.prevent="!busy && emit('close')"
  >
    <header>
      <h2 id="task-move-title">Move {{ task.title }}</h2>
      <button
        type="button"
        class="icon-button"
        aria-label="Close move form"
        :disabled="busy"
        @click="emit('close')"
      >
        <X />
      </button>
    </header>
    <p v-if="error" class="project-error" role="alert">{{ error }}</p>
    <form @submit.prevent="move && emit('move', move)">
      <fieldset :disabled="busy">
        <label>
          Column
          <select v-model="statusId" @change="beforeTaskId = null">
            <option
              v-for="status in statuses"
              :key="status.id"
              :value="status.id"
            >
              {{ status.name }}
            </option>
          </select>
        </label>
        <label>
          Position
          <select v-model="beforeTaskId">
            <option
              v-for="card in destinations"
              :key="card.id"
              :value="card.id"
            >
              Before {{ card.title }}
            </option>
            <option :value="null">End of column</option>
          </select>
        </label>
        <div class="project-actions">
          <button type="button" class="project-button" @click="emit('close')">
            Cancel
          </button>
          <button class="primary" :disabled="!move">Move card</button>
        </div>
      </fieldset>
    </form>
  </dialog>
</template>
