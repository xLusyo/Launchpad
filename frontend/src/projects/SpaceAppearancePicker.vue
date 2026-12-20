<script setup lang="ts">
import { Check } from "lucide-vue-next";
import {
  spaceColors,
  spaceIcons,
  type SpaceAppearance,
} from "./spaceAppearance";

const icon = defineModel<SpaceAppearance["icon"]>("icon", { required: true });
const color = defineModel<SpaceAppearance["color"]>("color", {
  required: true,
});

function label(value: string) {
  return value[0].toUpperCase() + value.slice(1);
}
</script>

<template>
  <div class="appearance-picker">
    <div role="group" aria-label="Icon">
      <div class="option-heading">
        <strong>Icon</strong>
        <label class="automatic">
          <input
            v-model="icon"
            type="radio"
            name="space-icon"
            :value="null"
            aria-label="Automatic icon"
          />
          <Check v-if="icon === null" /> Automatic
        </label>
      </div>
      <div class="options icons">
        <label
          v-for="(component, key) in spaceIcons"
          :key="key"
          :title="label(key)"
        >
          <input
            v-model="icon"
            type="radio"
            name="space-icon"
            :value="key"
            :aria-label="label(key)"
          />
          <component :is="component" aria-hidden="true" />
        </label>
      </div>
    </div>
    <div role="group" aria-label="Color">
      <div class="option-heading">
        <strong>Color</strong>
        <label class="automatic">
          <input
            v-model="color"
            type="radio"
            name="space-color"
            :value="null"
            aria-label="Automatic color"
          />
          <Check v-if="color === null" /> Automatic
        </label>
      </div>
      <div class="options colors">
        <label
          v-for="tone in spaceColors"
          :key="tone"
          :title="label(tone)"
          :data-tone="tone"
        >
          <input
            v-model="color"
            type="radio"
            name="space-color"
            :value="tone"
            :aria-label="label(tone)"
          />
          <span class="swatch"
            ><Check v-if="color === tone" aria-hidden="true"
          /></span>
        </label>
      </div>
    </div>
  </div>
</template>

<style scoped>
.appearance-picker {
  display: grid;
  grid-template-columns: 9fr 5fr;
  gap: 18px 32px;
  margin: 18px 0;
}
[role="group"] {
  min-width: 0;
  max-width: 100%;
}
.option-heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  font-size: 13px;
  line-height: 26px;
  margin-bottom: 10px;
}
.options {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  gap: 6px;
}
.icons {
  grid-template-columns: repeat(9, minmax(0, 1fr));
}
label {
  position: relative;
  justify-content: center;
  cursor: pointer;
  padding: 0;
  border: 1px solid transparent;
  border-radius: 7px;
  color: var(--secondary);
  height: 36px;
}
label input {
  position: absolute;
  inset: 0;
  opacity: 0;
  width: 100%;
  height: 100%;
  cursor: inherit;
  margin: 0;
}
label:has(:focus-visible) {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
.automatic {
  height: 26px;
  padding: 0 7px;
  font-size: 12px;
  gap: 4px;
}
.automatic svg {
  width: 13px;
  height: 13px;
}
.icons label,
.automatic {
  border-color: var(--border);
}
label:hover {
  background: var(--hover);
}
label:has(:checked) {
  border-color: var(--accent);
  background: var(--mint);
  color: var(--accent);
}
.swatch {
  display: grid;
  place-items: center;
  border-radius: 50%;
  background: var(--tone);
  color: light-dark(white, #17222b);
  width: 23px;
  height: 23px;
}
.swatch svg {
  stroke-width: 3;
  width: 14px;
  height: 14px;
}
.colors label:has(:checked) {
  border-color: var(--tone);
  background: var(--soft);
}
@container space-editor (max-width:570px) {
  .appearance-picker {
    grid-template-columns: minmax(0, 1fr);
  }
}
@container space-editor (min-width:390px) and (max-width:570px) {
  .colors {
    grid-template-columns: repeat(10, minmax(0, 1fr));
  }
}
@container space-editor (max-width:389px) {
  .icons {
    grid-template-columns: repeat(6, minmax(0, 1fr));
  }
}
</style>
