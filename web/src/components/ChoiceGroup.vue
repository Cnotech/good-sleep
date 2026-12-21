<script setup lang="ts">
import { useId } from "vue";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { Label } from "@/components/ui/label";
const id = useId();
defineProps<{
  title: string;
  options: readonly { value: string; name: string; description?: string }[];
  disabled?: boolean;
  compact?: boolean;
}>();
const model = defineModel<string>({ required: true });
</script>
<template>
  <div class="grid gap-2">
    <span :id="id" :class="compact ? 'sr-only' : 'text-sm font-medium'">{{
      title
    }}</span>
    <RadioGroup
      v-model="model"
      :aria-labelledby="id"
      :disabled="disabled"
      class="choice-group"
      :class="compact ? 'compact' : 'grid-cols-2 gap-2'"
    >
      <Label
        v-for="opt in options"
        :key="opt.value"
        :for="id + opt.value"
        class="choice"
        :class="{ chosen: model === opt.value }"
      >
        <RadioGroupItem
          :id="id + opt.value"
          :value="opt.value"
          :aria-label="opt.name"
          :aria-describedby="
            opt.description ? id + opt.value + '-description' : undefined
          "
        />
        <span
          >{{ opt.name
          }}<small
            v-if="opt.description"
            :id="id + opt.value + '-description'"
            class="block mt-1"
            >{{ opt.description }}</small
          ></span
        >
      </Label>
    </RadioGroup>
  </div>
</template>
