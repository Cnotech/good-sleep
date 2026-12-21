<script setup lang="ts">
import { Card } from "@/components/ui/card";

import { Badge } from "@/components/ui/badge";

import { computed, ref } from "vue";
import { useApp, cnTime, rate, minute, remain, type Row } from "./store";
import { Button } from "./components/ui/button";
import {
  Plus,
  ArrowRight,
  Timer,
  MonitorSmartphone,
  ChevronRight,
  Clock3,
} from "lucide-vue-next";
import Night from "./components/Night.vue";
import Modal from "./components/Modal.vue";
import DeviceIcon from "./components/DeviceIcon.vue";
import Chart from "./components/Chart.vue";
const s = useApp(),
  d = computed(() => s.data!),
  passId = ref(""),
  selected = computed(() =>
    d.value.devices.find((r) => r.data.id === passId.value),
  );
const limits = computed(
  () =>
    d.value.devices.filter((r) => ["限速中", "测试中"].includes(status(r)))
      .length,
);
const time = computed(() => cnTime(s.ts).slice(11, 19));
const hour = computed(() => Number(time.value.slice(0, 2)));
async function allow(minutes: number) {
  if (await s.act("pass", { id: passId.value, minutes }, "放行请求已提交"))
    passId.value = "";
}
function status(row: Row) {
  const st = s.status(row.data.router);
  if (st?.error || s.offline) return "状态未知";
  if (s.portMismatch(row.data)) return "接口不符";
  if (row.pass && row.pass <= s.ts) return "同步中";
  if (!st?.synced || s.pending(row)) return "同步中";
  if (row.testing) return "测试中";
  if (row.pass && row.pass > s.ts) return "临时放行";
  if (s.actual(row)) return "限速中";
  return row.data.rule ? "未限速" : "未绑定";
}
</script>
<template>
  <section class="hero">
    <Night />
    <div class="hero-text">
      <div class="greeting">
        {{
          hour < 5
            ? "夜深了"
            : hour < 12
              ? "早上好"
              : hour < 18
                ? "下午好"
                : "晚上好"
        }}<span>·</span
        ><span>明天是{{ d.tomorrow.off ? "节假日" : "工作日" }}</span>
      </div>
      <div class="bigtime">
        {{ time.slice(0, 5) }}<span>:{{ time.slice(-2) }}</span>
      </div>
      <div class="herostats">
        <span
          >管理终端 <b>{{ d.devices.length }}</b></span
        ><span
          >限速中 <b>{{ limits }}</b></span
        ><span
          >临时放行
          <b>{{
            d.devices.filter((v) => status(v) === "临时放行").length
          }}</b></span
        >
      </div>
    </div>
  </section>
  <div class="sectionhead">
    <h2>终端作息</h2>
    <RouterLink to="/devices" class="link">管理终端 <ArrowRight /></RouterLink>
  </div>
  <section class="cards" v-if="d.devices.length">
    <Card v-for="row in d.devices" :key="row.data.id" class="panel timeline">
      <div class="line">
        <DeviceIcon :icon="row.data.icon" />
        <div class="grow min-w-0">
          <h3>{{ row.data.name }}</h3>
          <p class="help">
            {{ s.router(row.data.router)?.name }} ·
            {{ s.rule(row.data.rule)?.name || "未绑定规则" }}
          </p>
        </div>
        <Badge
          variant="secondary"
          class="pill"
          :class="{
            accent: status(row) === '限速中' || status(row) === '测试中',
            warm: row.pass,
            danger: status(row) === '状态未知' || status(row) === '接口不符',
          }"
          >{{ status(row) }}</Badge
        >
      </div>
      <div class="line statusrow">
        <div v-if="row.pass && row.pass > s.ts" class="line">
          <Timer :size="17" />{{
            status(row) === "临时放行" ? "剩余" : "计划放行剩余"
          }}
          {{ remain(row.pass - s.ts) }}
        </div>
        <div v-else-if="row.desired" class="strong">
          <span v-if="row.testing" class="muted">测试 </span>
          <span v-else-if="status(row) !== '限速中'" class="muted">计划 </span>↓
          {{ rate(row.desired.down) }}　↑ {{ rate(row.desired.up) }}
        </div>
        <div v-else class="help">
          <Clock3 :size="14" class="inline mr-1" />{{
            row.window
              ? minute(row.window.stages[0].time) +
                " 开始 · " +
                (row.window.day.off ? "节假日" : "工作日")
              : "暂无生效计划"
          }}
        </div>
        <Button
          v-if="row.desired && status(row) === '限速中'"
          size="sm"
          variant="outline"
          class="ml-auto"
          @click="passId = row.data.id"
          ><Timer />临时放行</Button
        >
      </div>
      <Chart
        v-if="row.window"
        :w="row.window"
        :timeline="d.timelines[row.data.rule!]"
        :now="s.ts"
        :pass="row.pass"
      />
      <RouterLink v-else to="/devices" class="link py-4"
        >查看规则绑定 <ChevronRight
      /></RouterLink>
    </Card>
  </section>
  <Card v-else class="panel empty">
    <div class="devicon"><MonitorSmartphone /></div>
    <h2>{{ d.routers.length ? "选择要管理的终端" : "连接第一台路由器" }}</h2>
    <p>
      {{
        d.routers.length
          ? "从路由器发现终端，或手动输入 MAC 地址。"
          : "连接 OpenWrt，选择终端，再为它们安排作息。"
      }}
    </p>
    <div class="line justify-center flex-wrap">
      <Button as-child
        ><RouterLink :to="d.routers.length ? '/devices' : '/routers'"
          ><Plus />{{
            d.routers.length ? "添加终端" : "添加路由器"
          }}</RouterLink
        ></Button
      ><Button
        v-if="!d.routers.length"
        variant="outline"
        :disabled="s.busy"
        @click="s.act('demo', {}, '已添加模拟终端，不会控制真实设备')"
        >体验模拟设备</Button
      >
    </div>
  </Card>
  <Modal
    v-if="selected"
    :title="'临时放行 · ' + selected.data.name"
    description="到期后按当时的阶段恢复限速，最晚在本轮计划结束时失效。放行期间不能叠加时长。"
    @close="passId = ''"
  >
    <div class="grid grid-cols-2 gap-3">
      <Button
        v-for="m in [30, 60]"
        :key="m"
        :disabled="s.busy"
        @click="allow(m)"
        >{{ m === 30 ? "30 分钟" : "1 小时" }}</Button
      >
    </div></Modal
  >
</template>
