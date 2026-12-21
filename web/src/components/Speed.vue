<script setup lang="ts">
import { ref, computed } from "vue";
import { InputGroup, InputGroupInput } from "@/components/ui/input-group";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectValue,
  SelectItem,
} from "@/components/ui/select";
defineProps<{ label: string }>();
const value = defineModel<number | null>({ required: true });
const units = { "KB/s": 8000, "MB/s": 8000000, Kbps: 1000, Mbps: 1000000 };
type Unit = keyof typeof units;
const unit = ref<Unit>(value.value && value.value % 8000 ? "Kbps" : "KB/s");
const v = computed({
  get: () => (value.value == null ? "" : value.value / units[unit.value]),
  set: (n: string | number) => {
    value.value = n === "" ? null : Math.round(Number(n) * units[unit.value]);
  },
});
</script>
<template>
  <InputGroup class="speed">
    <InputGroupInput
      type="number"
      :min="8000 / units[unit]"
      step="any"
      placeholder="不限"
      v-model="v"
      :aria-label="label + '速度'"
    />
    <Select v-model="unit">
      <SelectTrigger :aria-label="label + '单位'" class="gap-1"
        ><SelectValue
      /></SelectTrigger>
      <SelectContent
        ><SelectItem v-for="(_, k) in units" :key="k" :value="k">{{
          k
        }}</SelectItem></SelectContent
      >
    </Select>
  </InputGroup>
</template>
