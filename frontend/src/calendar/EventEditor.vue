<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { DateTime } from "luxon";
import { X, Trash2 } from "lucide-vue-next";
import {
  change,
  destination,
  writable,
  type Body,
  type Entry,
  type CalendarSettings,
} from "./api";
import { value, remainingRules, type Occurrence } from "./schedule";
import type { Task } from "../projects/tasks/tasks";
const props = defineProps<{
  data: CalendarSettings;
  zone: string;
  entry?: Entry;
  time?: Occurrence;
  task?: Task;
}>();
const emit = defineEmits<{ close: []; saved: [] }>();
const dialog = ref<HTMLDialogElement>();
onMounted(() => dialog.value?.showModal());
const entry = props.entry,
  b = entry?.body;
const source = ref(
  entry?.sourceId ?? destination(props.data, props.task?.listId ?? 0),
);
const calendar = computed(() =>
  props.data.sources.find((s) => s.id === source.value),
);
const readOnly = computed(() => !calendar.value || !writable(calendar.value));
const guest = b?.organizer?.self === false;
const locked = computed(
  () => readOnly.value || guest || b?.locked || entry?.kind === "deadline",
);
const repeats = !!b?.recurrence?.length;
const original = props.time?.start;
const scope = ref(
  repeats ? (entry?.pending ? "series" : "occurrence") : "event",
);
const firstOccurrence =
  original &&
  (b?.start?.date === original ||
    Date.parse(original) === Date.parse(value(b?.start) ?? ""));
const title = ref(b?.summary ?? props.task?.title ?? "");
const location = ref(b?.location ?? "");
const description = ref(b?.description ?? "");
const attendees = ref(b?.attendees?.map((a) => a.email).join(", ") ?? "");
const zone = ref(b?.start?.timeZone ?? props.zone);
const allDay = ref(!!b?.start?.date);
const now = DateTime.now()
  .setZone(zone.value)
  .plus({ hours: 1 })
  .startOf("hour");
function field(s: string | undefined, end = false) {
  const date = s
    ? DateTime.fromISO(s, { zone: zone.value })
    : now.plus({ hours: end ? 1 : 0 });
  return allDay.value
    ? date.minus({ days: end ? 1 : 0 }).toFormat("yyyy-MM-dd")
    : date.toFormat("yyyy-MM-dd'T'HH:mm");
}
const start = ref(
  field(
    scope.value === "series" ? value(b?.start) : (original ?? value(b?.start)),
  ),
);
const end = ref(
  field(
    scope.value === "series"
      ? value(b?.end)
      : (props.time?.end ?? value(b?.end)),
    true,
  ),
);
function switchScope() {
  const master = scope.value === "series";
  start.value = field(master ? value(b?.start) : original);
  end.value = field(master ? value(b?.end) : props.time?.end, true);
}
function switchDay() {
  start.value = start.value.slice(0, 10) + (allDay.value ? "" : "T09:00");
  end.value = end.value.slice(0, 10) + (allDay.value ? "" : "T10:00");
}
const repeat = ref(repeats ? "keep" : "");
const interval = ref(1);
const until = ref("");
const busy = ref(false),
  error = ref(""),
  deleting = ref(false);
function moment(s: string) {
  const dt = DateTime.fromISO(s, { zone: zone.value });
  if (
    !dt.isValid ||
    dt.toFormat(allDay.value ? "yyyy-MM-dd" : "yyyy-MM-dd'T'HH:mm") !== s
  )
    throw new Error("Check the date, time and time zone.");
  return dt;
}
function endpoints(): Pick<Body, "start" | "end"> {
  const a = moment(start.value),
    z = moment(end.value);
  return {
    start: allDay.value
      ? { date: a.toISODate()! }
      : { dateTime: a.toISO()!, timeZone: zone.value },
    end: allDay.value
      ? { date: z.plus({ days: 1 }).toISODate()! }
      : { dateTime: z.toISO()!, timeZone: zone.value },
  };
}

function body(): Body {
  const result: Body = {
    summary: title.value.trim(),
    location: location.value,
    description: description.value,
    ...endpoints(),
  };
  const emails = Array.from(
    new Set(
      attendees.value
        .split(/[,;\n]/)
        .map((s) => s.trim())
        .filter(Boolean),
    ),
  );
  if (emails.length || b?.attendees?.length)
    result.attendees = emails.map(
      (email) => b?.attendees?.find((g) => g.email === email) ?? { email },
    );
  if (repeat.value === "keep")
    result.recurrence =
      scope.value === "following" && entry && original
        ? remainingRules(entry, original)
        : b?.recurrence;
  else if (repeat.value) {
    const stop = until.value
      ? DateTime.fromISO(until.value, { zone: zone.value }).endOf("day")
      : null;
    if (stop && stop < moment(start.value))
      throw new Error("Choose a repeat end date after the start.");
    result.recurrence = [
      "RRULE:FREQ=" +
        repeat.value +
        ";INTERVAL=" +
        interval.value +
        (stop
          ? ";UNTIL=" +
            (allDay.value
              ? stop.toFormat("yyyyMMdd")
              : stop.toUTC().toFormat("yyyyMMdd'T'HHmmss'Z'"))
          : ""),
    ];
  } else if (repeats) result.recurrence = [];
  return result;
}
async function save(action: string, response?: string) {
  busy.value = true;
  error.value = "";
  try {
    const boundary = original
      ? DateTime.fromISO(original, { zone: zone.value })
      : null;
    const cutoff = allDay.value
      ? boundary?.minus({ days: 1 }).toFormat("yyyyMMdd")
      : boundary
          ?.toUTC()
          .minus({ seconds: 1 })
          .toFormat("yyyyMMdd'T'HHmmss'Z'");
    await change({
      kind: "event",
      edit: {
        sourceId: source.value,
        id: entry?.id,
        revision: entry?.revision,
        taskId: props.task?.id,
        action,
        scope:
          scope.value === "following" && firstOccurrence
            ? "series"
            : scope.value,
        original,
        cutoff,
        response,
        body:
          action === "respond" && scope.value === "occurrence"
            ? endpoints()
            : action === "delete" || action === "respond"
              ? {}
              : body(),
      },
    });
    emit("saved");
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}
</script>
<template>
  <dialog
    ref="dialog"
    class="calendar-dialog"
    aria-labelledby="event-heading"
    @cancel.prevent="emit('close')"
  >
    <div class="calendar-line">
      <h2 id="event-heading">
        {{ task ? "Schedule work" : entry ? "Event details" : "New event" }}
      </h2>
      <button type="button" aria-label="Close event" @click="emit('close')">
        <X />
      </button>
    </div>
    <p v-if="error" class="project-error" role="alert">{{ error }}</p>
    <form @submit.prevent="save(entry ? 'update' : 'create')">
      <label v-if="!entry"
        >Calendar<select required v-model="source" :disabled="!!task">
          <option
            v-for="s in data.sources.filter(writable)"
            :key="s.id"
            :value="s.id"
          >
            {{ s.name }}
          </option>
        </select></label
      >
      <p v-else>{{ calendar?.name }} {{ readOnly ? " · Read only" : "" }}</p>
      <fieldset :disabled="locked || busy">
        <label>Title<input required v-model="title" maxlength="512" /></label>
        <label v-if="repeats && !guest"
          >Apply to<select v-model="scope" @change="switchScope">
            <option value="occurrence" :disabled="!!entry?.pending">
              This event
            </option>
            <option value="following" :disabled="!!entry?.pending">
              This and following events
            </option>
            <option value="series">All events</option>
          </select></label
        >
        <label v-if="!task && !entry?.kind && !repeats"
          >All day<input type="checkbox" v-model="allDay" @change="switchDay"
        /></label>
        <label
          >Starts<input
            required
            v-model="start"
            :type="allDay ? 'date' : 'datetime-local'"
        /></label>
        <label
          >Ends<input
            required
            v-model="end"
            :type="allDay ? 'date' : 'datetime-local'"
        /></label>
        <label v-if="!allDay">Time zone<input required v-model="zone" /></label>
        <template
          v-if="
            !task &&
            !entry?.kind &&
            scope !== 'occurrence' &&
            !b?.recurringEventId
          "
        >
          <label
            >Repeat<select aria-label="Repeat" v-model="repeat">
              <option v-if="repeats" value="keep">
                Keep existing schedule
              </option>
              <option value="">Does not repeat</option>
              <option value="DAILY">Daily</option>
              <option value="WEEKLY">Weekly</option>
              <option value="MONTHLY">Monthly</option>
              <option value="YEARLY">Yearly</option>
            </select></label
          >
          <template v-if="repeat && repeat !== 'keep'"
            ><label
              >Interval<input
                type="number"
                min="1"
                max="999"
                required
                v-model.number="interval" /></label
            ><label>Repeat until<input type="date" v-model="until" /></label
          ></template>
        </template>
        <label>Location<input v-model="location" /></label>
        <label>Description<textarea v-model="description" rows="3" /></label>
        <label
          >Guests<textarea
            v-model="attendees"
            rows="2"
            placeholder="Email addresses separated by commas"
          />
        </label>
      </fieldset>
      <p v-if="scope === 'following'">
        This changes the schedule from this date onward. Individual exceptions
        may need to be scheduled again.
      </p>
      <ul v-if="b?.attendees?.length">
        <li v-for="person in b.attendees" :key="person.email">
          {{ person.email }} · {{ person.responseStatus ?? "Awaiting reply" }}
        </li>
      </ul>
      <p v-if="attendees || b?.attendees?.length">
        Review guest updates in Calendar before sending.
      </p>
      <div
        v-if="guest && !readOnly && b?.attendees?.some((a) => a.self)"
        class="advanced-actions"
      >
        <label v-if="repeats">
          Reply for
          <select v-model="scope" @change="switchScope">
            <option value="occurrence" :disabled="!!entry?.pending">
              This event
            </option>
            <option value="series">All events</option>
          </select>
        </label>
        RSVP
        <button
          v-for="(label, key) in {
            accepted: 'Yes',
            tentative: 'Maybe',
            declined: 'No',
          }"
          type="button"
          class="project-button"
          :disabled="busy"
          :key="key"
          @click="save('respond', key)"
        >
          {{ label }}
        </button>
      </div>
      <div v-if="!locked" class="calendar-line">
        <button
          v-if="entry"
          type="button"
          class="project-button"
          :disabled="busy"
          @click="deleting ? save('delete') : (deleting = true)"
        >
          <Trash2 />{{ deleting ? "Confirm deletion" : "Delete" }}
        </button>
        <button type="submit" class="primary" :disabled="busy">
          {{ task ? "Reserve time" : "Save event" }}
        </button>
      </div>
    </form>
  </dialog>
</template>
