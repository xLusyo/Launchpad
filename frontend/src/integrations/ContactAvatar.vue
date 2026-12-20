<script setup lang="ts">
import { initials } from "../navigation";
import type { Contact } from "./types";
defineProps<{ contact: Contact }>();
</script>
<template>
  <span
    class="contact-avatar"
    aria-hidden="true"
    :data-tone="(contact.id - 1) % 6"
    >{{ initials(contact.name) }}</span
  >
</template>
<style scoped>
.contact-avatar {
  display: grid;
  place-items: center;
  width: 38px;
  height: 38px;
  flex: none;
  background: color-mix(in srgb, var(--tone) 12%, var(--paper));
  color: color-mix(in srgb, var(--tone) 78%, var(--ink));
  font-size: 14px;
  font-weight: 650;
  border-radius: 50%;
}
@media (max-height: 810px) and (min-width: 740px) {
  .contact-avatar {
    height: 32px;
    width: 32px;
    font-size: 13px;
  }
}
</style>
