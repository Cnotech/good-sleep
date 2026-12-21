<script setup lang="ts">
import { Alert, AlertDescription } from "@/components/ui/alert";
import { CircleAlert } from "lucide-vue-next";
</script>
<template>
  <Alert class="warning"
    ><CircleAlert /><AlertDescription class="text-inherit"
      ><slot /></AlertDescription
  ></Alert>
</template>
