<script setup lang="ts">
import { EthernetPort, Globe } from "lucide-vue-next";
import { isUplink, type Router, type Report } from "@/store";
import Notice from "./Notice.vue";

defineProps<{ router: Router; report?: Report }>();
</script>
<template>
  <div class="grid gap-3 text-sm">
    <div class="flex items-center gap-2 flex-wrap">
      <EthernetPort class="size-4 text-[var(--chart)]" />
      <span class="font-medium">LAN 限速接口</span>
      <span class="mono bg-secondary rounded-md px-2 py-1">{{
        router.interface
      }}</span>
      <slot />
    </div>
    <template v-if="report?.version">
      <div class="flex items-start gap-2">
        <Globe class="mt-0.5 size-4 shrink-0 text-[var(--teal)]" />
        <div class="grow grid gap-1.5">
          <span class="font-medium"
            >外网出口 <span class="help">按默认路由识别</span></span
          >
          <div
            v-for="(routes, i) in [report.wan4, report.wan6]"
            :key="i"
            class="grid grid-cols-[3rem_minmax(0,1fr)] gap-1 items-baseline"
          >
            <span class="muted">{{ i === 0 ? "IPv4" : "IPv6" }}</span>
            <div v-if="routes?.length" class="grid gap-1 break-all">
              <div
                v-for="w in routes"
                :key="w.device"
                class="flex flex-wrap items-baseline gap-x-2"
              >
                <b class="mono">{{ w.device }}</b>
                <span v-if="w.logical && w.logical !== w.device" class="help">{{
                  w.logical
                }}</span>
                <span v-if="w.physical && w.physical !== w.device" class="help"
                  >底层接口 {{ w.physical }}</span
                >
              </div>
            </div>
            <span v-else class="muted">未检测到默认路由</span>
          </div>
        </div>
      </div>
      <Notice v-if="isUplink(report, router.interface)">
        {{ router.interface }} 是外网出口，请改选终端接入的 LAN 接口。
      </Notice>
    </template>
  </div>
</template>
