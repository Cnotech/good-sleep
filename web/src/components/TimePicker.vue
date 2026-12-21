<script setup lang="ts">
import { computed, ref, useId, nextTick } from "vue";
import { Clock3 } from "lucide-vue-next";
import { Button } from "@/components/ui/button";
import { Field, FieldLabel, FieldError } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Separator } from "@/components/ui/separator";
import { pad } from "@/store";

defineProps<{ id?: string; label: string }>();
const model = defineModel<string>({ required: true });
const uid = useId();
const open = ref(false);
const panel = ref<HTMLElement>();
const parts = [
  { key: "hour", name: "小时", count: 24 },
  { key: "minute", name: "分钟", count: 60 },
] as const;
type Part = (typeof parts)[number]["key"];
const draft = ref({ hour: "00", minute: "00" });
const invalid = computed(() =>
  parts.find(
    ({ key, count }) =>
      !/^\d{1,2}$/.test(draft.value[key]) || Number(draft.value[key]) >= count,
  ),
);

function show(value: boolean) {
  if (value) {
    const [hour, minute] = model.value.split(":");
    draft.value = { hour, minute };
  }
  open.value = value;
}
function confirm() {
  if (invalid.value) return;
  model.value = parts.map(({ key }) => pad(Number(draft.value[key]))).join(":");
  open.value = false;
}
function reveal(key: Part, focus = false) {
  const column = panel.value?.querySelector<HTMLElement>(
    '[data-part="' + key + '"]',
  );
  const viewport = column?.querySelector<HTMLElement>(
    '[data-slot="scroll-area-viewport"]',
  );
  const current = column?.querySelector<HTMLElement>(
    '[role="radio"][aria-checked="true"]',
  );
  if (!viewport || !current) return;
  if (focus) current.focus({ preventScroll: true });
  viewport.scrollTop +=
    current.getBoundingClientRect().top -
    viewport.getBoundingClientRect().top -
    (viewport.clientHeight - current.offsetHeight) / 2;
}
function onShow() {
  requestAnimationFrame(() => {
    reveal("hour", true);
    reveal("minute");
  });
}
function update(key: Part, value: string | number) {
  draft.value[key] = String(value);
  nextTick(() => reveal(key));
}
function move(part: (typeof parts)[number], step: number) {
  const n = Number(draft.value[part.key]) || 0;
  update(part.key, pad((n + step + part.count) % part.count));
}
function selectText(e: FocusEvent) {
  (e.target as HTMLInputElement).select();
}
</script>
<template>
  <Popover :open="open" @update:open="show">
    <PopoverTrigger as-child>
      <Button
        :id="id"
        type="button"
        variant="outline"
        class="time-trigger"
        :aria-label="label + ' ' + model"
      >
        <Clock3 aria-hidden="true" /><span>{{ model }}</span>
      </Button>
    </PopoverTrigger>
    <PopoverContent
      class="time-picker"
      :aria-label="label"
      :collision-padding="10"
      :side-offset="6"
      @open-auto-focus.prevent="onShow"
    >
      <div ref="panel" class="grid grid-cols-2 gap-3">
        <Field
          v-for="part in parts"
          :key="part.key"
          :data-part="part.key"
          class="min-w-0 gap-1.5"
        >
          <FieldLabel
            :for="uid + part.key"
            class="justify-center text-xs text-muted-foreground"
            >{{ part.name }}</FieldLabel
          >
          <Input
            :id="uid + part.key"
            class="text-center tabular-nums"
            inputmode="numeric"
            autocomplete="off"
            maxlength="2"
            :model-value="draft[part.key]"
            :aria-invalid="invalid?.key === part.key"
            @update:model-value="(v) => update(part.key, v)"
            @focus="selectText"
            @keydown.enter.prevent.stop="confirm"
            @keydown.up.prevent="move(part, 1)"
            @keydown.down.prevent="move(part, -1)"
          />
          <ScrollArea class="time-scroll" type="always">
            <RadioGroup
              :model-value="
                draft[part.key] === '' ? '' : pad(Number(draft[part.key]))
              "
              :aria-label="part.name"
              orientation="vertical"
              class="gap-0.5 p-0.5 pr-3"
              @update:model-value="(v) => (draft[part.key] = String(v))"
            >
              <RadioGroupItem
                v-for="i in part.count"
                :key="i"
                :value="pad(i - 1)"
                :aria-label="pad(i - 1)"
                class="time-option"
                ><template #label>{{ pad(i - 1) }}</template></RadioGroupItem
              >
            </RadioGroup>
          </ScrollArea>
        </Field>
      </div>
      <FieldError v-if="invalid"
        >{{ invalid.name }}范围为 00 至 {{ invalid.count - 1 }}</FieldError
      >
      <Separator class="my-2" />
      <div class="flex gap-2">
        <Button
          type="button"
          variant="ghost"
          class="flex-1"
          size="sm"
          @click="open = false"
          >取消</Button
        >
        <Button
          type="button"
          class="flex-1"
          size="sm"
          :disabled="!!invalid"
          @click="confirm"
          >确定</Button
        >
      </div>
    </PopoverContent>
  </Popover>
</template>
<style>
.time-trigger {
  justify-content: flex-start;
  gap: 9px;
  padding-inline: 12px;
  height: 39px;
  font-weight: 500;
  font-variant-numeric: tabular-nums;
}
.time-trigger svg {
  color: var(--muted);
}
.time-trigger[data-state="open"] {
  border-color: var(--chart);
  box-shadow: 0 0 0 3px var(--tint);
}
.time-picker {
  z-index: 70;
  padding: 12px;
  width: min(240px, calc(100vw - 20px));
  border-radius: 14px;
  max-height: var(--reka-popover-content-available-height);
  overflow: auto;
  overscroll-behavior: contain;
}
.time-scroll {
  height: clamp(
    90px,
    calc(var(--reka-popover-content-available-height, 350px) - 160px),
    182px
  );
}
.time-scroll [data-slot="scroll-area-viewport"] {
  overscroll-behavior: contain;
}
.time-picker .time-option[data-slot] {
  display: grid;
  place-content: center;
  width: 100%;
  height: 34px;
  aspect-ratio: auto;
  background: transparent;
  box-shadow: none;
  color: var(--ink);
  border: none;
  border-radius: 7px;
  font-variant-numeric: tabular-nums;
}

.time-picker .time-option:hover {
  background: var(--soft);
}
.time-picker .time-option[data-state="checked"] {
  color: var(--chart);
  background: var(--tint);
  font-weight: 600;
}
.time-picker .time-option:focus-visible {
  outline: 2px solid var(--chart);
  outline-offset: -2px;
}
.time-picker .time-option [data-slot="radio-group-indicator"] {
  display: none;
}
@media (max-width: 560px) {
  .time-trigger {
    padding-inline: 7px;
    gap: 5px;
    justify-content: center;
  }
}
</style>
