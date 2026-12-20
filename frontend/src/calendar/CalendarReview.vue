<script setup lang="ts">
import { ref } from "vue";
import { change, type Entry, type CalendarSettings, type Body } from "./api";
import { value } from "./schedule";
defineProps<{ data: CalendarSettings }>();
const emit = defineEmits<{ changed: [] }>();
const busy = ref(false),
  error = ref("");
function summary(b: Body | null) {
  if (!b || b.status === "cancelled") return "No saved event";
  return [
    b.summary,
    value(b.start),
    value(b.end),
    b.location,
    b.description,
    b.recurrence?.join(" "),
    b.attendees
      ?.map((g) => g.email + " (" + (g.responseStatus ?? "invited") + ")")
      .join(", "),
  ]
    .filter(Boolean)
    .join(" · ");
}
async function decide(e: Entry, local: boolean) {
  busy.value = true;
  error.value = "";
  try {
    await change({ kind: "resolve", id: e.id, revision: e.revision, local });
    emit("changed");
  } catch (reason) {
    error.value = String(reason);
  } finally {
    busy.value = false;
  }
}
</script>
<template>
  <details v-if="data.pending.length" class="calendar-review">
    <summary>
      {{ data.pending.length }} pending calendar
      {{ data.pending.length === 1 ? "change" : "changes" }} · Review
    </summary>
    <p role="alert" v-if="error">{{ error }}</p>
    <article v-for="e in data.pending" :key="e.id">
      <strong
        >{{ e.action }} · {{ e.pending }} ·
        {{ data.sources.find((s) => s.id === e.sourceId)?.name }}</strong
      >
      <p v-if="e.body._instance || e.body.recurringEventId">This event only</p>
      <p
        v-else-if="
          e.body.recurrence?.length || e.remoteJson?.recurrence?.length
        "
      >
        This change affects a recurring series.
      </p>
      <p v-if="e.lastError">{{ e.lastError }}</p>
      <p>Launchpad · {{ summary(e.body) }}</p>
      <p v-if="e.remoteJson || e.pending === 'conflict'">
        Google · {{ summary(e.remoteJson) }}
      </p>
      <div class="advanced-actions" v-if="e.pending !== 'sending'">
        <button
          v-if="e.pending !== 'queued'"
          type="button"
          class="primary"
          :disabled="busy || data.state !== 'connected'"
          @click="decide(e, true)"
        >
          {{
            e.pending === "conflict"
              ? "Keep Launchpad"
              : e.action === "delete"
                ? "Confirm removal"
                : "Approve change"
          }}
        </button>
        <button
          type="button"
          class="project-button"
          :disabled="busy"
          @click="decide(e, false)"
        >
          {{ e.pending === "conflict" ? "Keep Google" : "Discard change" }}
        </button>
      </div>
    </article>
  </details>
</template>
