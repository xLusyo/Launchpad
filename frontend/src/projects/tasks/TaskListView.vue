<script setup lang="ts">
import { ChevronDown, ChevronRight } from "lucide-vue-next";
import { ref } from "vue";
import type { Preferences } from "../../time";
import type { Status } from "../organization";
import TaskQuickAdd from "./TaskQuickAdd.vue";
import TaskRow from "./TaskRow.vue";
import type { ApplyTaskChange, Task } from "./tasks";

defineProps<{
  statuses: Status[];
  rootsByStatus: Map<number, Task[]>;
  childrenByParent: Map<number, Task[]>;
  expanded: Set<number>;
  dateFormat: Preferences["dateFormat"];
  busy: boolean;
  apply: ApplyTaskChange;
}>();
const emit = defineEmits<{ open: [id: number]; "toggle-task": [id: number] }>();
const collapsed = ref(new Set<number>());

function toggleStatus(id: number) {
  if (collapsed.value.has(id)) collapsed.value.delete(id);
  else collapsed.value.add(id);
}
</script>

<template>
  <TaskQuickAdd :busy="busy" :apply="apply" />
  <div class="task-columns" aria-hidden="true">
    <span>Task</span><span>Status</span><span>Priority</span
    ><span>Due date</span>
  </div>
  <section v-for="status in statuses" :key="status.id" class="task-group">
    <h2>
      <button
        type="button"
        :aria-expanded="!collapsed.has(status.id)"
        @click="toggleStatus(status.id)"
      >
        <ChevronRight v-if="collapsed.has(status.id)" /><ChevronDown v-else />
        <span class="status-dot" :data-category="status.category"></span>
        {{ status.name }}
        <span class="task-count">{{
          rootsByStatus.get(status.id)?.length ?? 0
        }}</span>
      </button>
    </h2>
    <template v-if="!collapsed.has(status.id)">
      <ul v-if="rootsByStatus.get(status.id)?.length">
        <li v-for="task in rootsByStatus.get(status.id)" :key="task.id">
          <TaskRow
            :task="task"
            :statuses="statuses"
            :busy="busy"
            :date-format="dateFormat"
            :subtask-count="childrenByParent.get(task.id)?.length"
            :expanded="expanded.has(task.id)"
            @open="emit('open', task.id)"
            @toggle="emit('toggle-task', task.id)"
            @status="
              apply({
                action: 'set_status',
                taskId: task.id,
                statusId: $event,
              })
            "
            @priority="
              apply({
                action: 'set_priority',
                taskId: task.id,
                priority: $event,
              })
            "
          />
          <ul v-if="expanded.has(task.id)">
            <li v-for="child in childrenByParent.get(task.id)" :key="child.id">
              <TaskRow
                :task="child"
                :statuses="statuses"
                :busy="busy"
                :date-format="dateFormat"
                @open="emit('open', child.id)"
                @status="
                  apply({
                    action: 'set_status',
                    taskId: child.id,
                    statusId: $event,
                  })
                "
                @priority="
                  apply({
                    action: 'set_priority',
                    taskId: child.id,
                    priority: $event,
                  })
                "
              />
            </li>
          </ul>
        </li>
      </ul>
      <p v-else class="task-group-empty">No tasks</p>
    </template>
  </section>
</template>
