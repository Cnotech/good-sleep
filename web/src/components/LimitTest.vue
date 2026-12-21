<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import {
  ArrowDown,
  ArrowUp,
  CheckCircle2,
  Gauge,
  LoaderCircle,
  Square,
} from "lucide-vue-next";
import { rate, useApp, type Device, type Limit } from "@/store";
import { Button } from "./ui/button";
import { DialogFooter } from "./ui/dialog";
import DeviceIcon from "./DeviceIcon.vue";
import Modal from "./Modal.vue";
import Notice from "./Notice.vue";
import Speed from "./Speed.vue";

const props = defineProps<{ device: Device }>();
const emit = defineEmits<{ close: [] }>();
const s = useApp();
const { id, router, mac } = props.device;
const revision = s.data!.revision;
const row = computed(() => s.data?.devices.find((r) => r.data.id === id));
const status = computed(() => s.status(router));
const mismatch = computed(() => s.portMismatch(props.device));
const upload = computed(() => status.value?.report.upload);
const limit = ref<Limit>({ down: 1_600_000, up: null });
const token = ref("");
const applied = computed(() => {
  const actual = status.value?.applied[mac];
  return (
    row.value?.testing &&
    actual?.down === limit.value.down &&
    actual.up === limit.value.up
  );
});
let renewTimer: number | undefined;
let syncTimer: number | undefined;
let closed = false;

async function start() {
  if (token.value || closed) return;
  await s.task(async () => {
    const result = await s.request<{ token: string }>("test_start", {
      id,
      revision,
      limit: limit.value,
    });
    token.value = result.token;
    if (closed) return stop();
    renewTimer = window.setInterval(renew, 15000);
    void sync();
  });
}
async function sync() {
  await s.refresh();
  if (token.value && !applied.value && !s.offline && !status.value?.error)
    syncTimer = window.setTimeout(sync, 1000);
}
async function renew() {
  try {
    await s.request("test_renew", { id, token: token.value });
  } catch {
    if (!closed) {
      await stop();
      if (!closed) s.toast("无法继续测试，请检查连接后重试。", true);
    }
  }
}
async function stop() {
  window.clearInterval(renewTimer);
  window.clearTimeout(syncTimer);
  const current = token.value;
  token.value = "";
  if (!current) return;
  try {
    await s.request("test_stop", { id, token: current });
    await s.refresh();
  } catch {
    s.toast(
      "无法确认恢复。测试将在最后一次续期后 60 秒到期，请检查路由器状态。",
      true,
    );
  }
}
function leave() {
  closed = true;
  void stop();
  emit("close");
}
window.addEventListener("pagehide", leave);
onBeforeUnmount(() => {
  window.removeEventListener("pagehide", leave);
  closed = true;
  void stop();
});
</script>
<template>
  <Modal title="限速测试" @close="emit('close')">
    <div class="line">
      <DeviceIcon :icon="device.icon" />
      <div>
        <h3>{{ device.name }}</h3>
        <p class="help">
          {{ s.router(router)?.name }} · {{ s.router(router)?.interface }} ·
          <span class="mono">{{ mac }}</span>
        </p>
      </div>
    </div>
    <form class="stack" @submit.prevent="start">
      <Notice v-if="mismatch">{{ mismatch }}</Notice>
      <div v-if="token" class="softbox" role="status">
        <Notice v-if="s.offline">连接中断，暂时无法确认限速状态。</Notice>
        <Notice v-else-if="status?.error">{{ status.error }}</Notice>
        <template v-else-if="applied">
          <div class="line font-medium">
            <CheckCircle2 :size="17" />测试规则已下发
          </div>
          <p v-if="!mismatch" class="help">请在终端上测速，核对实际网速。</p>
        </template>
        <div v-else class="line">
          <LoaderCircle class="animate-spin" :size="17" />正在等待路由器确认…
        </div>
        <div class="between">
          <span>下载上限</span><b>{{ rate(limit.down) }}</b>
        </div>
        <div class="between">
          <span>上传上限</span><b>{{ rate(limit.up) }}</b>
        </div>
      </div>
      <template v-else>
        <div class="cols">
          <div class="field">
            <span class="flex items-center gap-1 text-sm font-medium"
              ><ArrowDown
                :size="16"
                class="text-[var(--chart)]"
              />下载上限</span
            >
            <Speed v-model="limit.down" label="下载" />
          </div>
          <div class="field">
            <span class="flex items-center gap-1 text-sm font-medium"
              ><ArrowUp :size="16" class="text-[var(--teal)]" />上传上限</span
            >
            <Speed v-if="upload" v-model="limit.up" label="上传" />
            <p v-else class="help">当前接口不支持上传限速</p>
          </div>
        </div>
        <p class="help">留空表示该方向不限速，至少填写一项。</p>
      </template>
      <p class="help">
        仅对这台终端生效。{{
          device.rule
            ? "关闭弹窗后恢复当时的计划或临时放行状态。"
            : "当前未绑定规则，关闭弹窗后恢复为不限速。"
        }}
      </p>
      <DialogFooter class="actions flex-row">
        <Button v-if="token" type="button" @click="emit('close')"
          ><Square />结束测试并恢复</Button
        >
        <template v-else>
          <Button
            type="button"
            variant="ghost"
            :disabled="s.busy"
            @click="emit('close')"
            >取消</Button
          >
          <Button
            type="submit"
            :disabled="s.busy || !!mismatch || (!limit.down && !limit.up)"
            ><Gauge />开始测试</Button
          >
        </template>
      </DialogFooter>
    </form>
  </Modal>
</template>
