<script setup lang="ts">
import { Card } from "@/components/ui/card";

import Notice from "@/components/Notice.vue";

import { Badge } from "@/components/ui/badge";

import ChoiceGroup from "@/components/ChoiceGroup.vue";

import { computed, ref, watch } from "vue";
import { ChevronLeft, ChevronRight, SlidersHorizontal } from "lucide-vue-next";
import { Button } from "./components/ui/button";
import { useApp, ymd, dayLabel, minute, rate, type Entry } from "./store";
const s = useApp(),
  date = ref(s.data!.date),
  month = computed(() => date.value.slice(0, 7)),
  entries = ref<Entry[]>([]),
  selected = computed(() =>
    entries.value.find((e) => e.day.date === date.value),
  );
function move(n: number) {
  const d = new Date(month.value + "-01T00:00:00Z");
  d.setUTCMonth(d.getUTCMonth() + n);
  date.value = ymd(d);
}
watch(
  [month, () => s.data?.revision, () => s.data?.updated],
  async (_, __, onCleanup) => {
    let stale = false;
    onCleanup(() => (stale = true));
    const start = new Date(month.value + "-01T00:00:00Z");
    start.setUTCDate(1 - ((start.getUTCDay() + 6) % 7));
    try {
      const rows = await s.request<Entry[]>("calendar", { date: ymd(start) });
      if (!stale) entries.value = rows;
    } catch (e) {
      s.toast(String(e), true);
    }
  },
  { immediate: true },
);
const options = [
  { value: "auto", name: "跟随日历" },
  { value: "work", name: "工作日" },
  { value: "off", name: "节假日" },
];
const manual = computed({
  get: () =>
    selected.value?.day.manual == null
      ? "auto"
      : selected.value.day.manual
        ? "off"
        : "work",
  set: (value: string) => {
    if (!s.busy)
      void s.act(
        "override",
        { date: date.value, off: value === "auto" ? null : value === "off" },
        "已更新日期类型",
      );
  },
});
</script>
<template>
  <div class="sectionhead">
    <div>
      <h2>中国大陆日历</h2>
      <p class="help">选择日期可手动纠正，修正对全部规则生效。</p>
    </div>
    <RouterLink to="/settings" class="link"
      ><SlidersHorizontal />数据管理</RouterLink
    >
  </div>
  <div class="calendar-layout">
    <Card class="panel stack">
      <div class="between">
        <h2>{{ month.slice(0, 4) }} 年 {{ Number(month.slice(5)) }} 月</h2>
        <div class="line">
          <Button
            size="icon"
            variant="ghost"
            aria-label="上月"
            :disabled="month <= '2000-02'"
            @click="move(-1)"
            ><ChevronLeft /></Button
          ><Button variant="outline" size="sm" @click="date = s.data!.date"
            >今天</Button
          ><Button
            size="icon"
            variant="ghost"
            aria-label="下月"
            :disabled="month >= '2100-12'"
            @click="move(1)"
            ><ChevronRight
          /></Button>
        </div>
      </div>
      <div class="month">
        <small v-for="l in '一二三四五六日'" :key="l">{{ l }}</small>
        <Button
          variant="ghost"
          v-for="{ day: d } in entries"
          :key="d.date"
          :aria-label="d.date"
          :aria-pressed="date === d.date"
          :disabled="d.date < '2000-02-01' || d.date > '2100-12-31'"
          :class="{
            dim: d.date.slice(0, 7) !== month,
            off: d.off,
            today: d.date === s.data!.date,
            picked: date === d.date,
          }"
          @click="date = d.date"
        >
          <b>{{ Number(d.date.slice(8)) }}</b><small>{{
            d.manual != null
              ? "手动"
              : d.label === "工作日"
                ? ""
                : d.label === "周末"
                  ? "休"
                  : d.off
                    ? d.label.slice(0, 3)
                    : "补班"
          }}</small>
        </Button>
      </div>
      <div class="line help">
        <Badge variant="secondary" class="pill accent">节假日</Badge> 含周末 ·
        其余为工作日
      </div>
    </Card>
    <Card v-if="selected" class="panel stack">
      <div class="between">
        <h3>{{ dayLabel(date) }}</h3>
        <Badge
          variant="secondary"
          class="pill"
          :class="{ accent: selected.day.off }"
          >{{ selected.day.off ? "节假日" : "工作日" }}</Badge
        >
      </div>
      <p class="help">
        默认安排为{{ selected.day.label }}。{{
          selected.day.manual != null ? "已手动修正。" : ""
        }}
      </p>
      <Notice v-if="selected.day.missing">
        缺少本年度日历，默认按星期判断。
      </Notice>
      <ChoiceGroup
        compact
        title="日期类型"
        v-model="manual"
        :disabled="s.busy"
        :options="options"
      />
      <h3>当日计划</h3>
      <p class="help">按规则的起床日或开始日归属，临时放行不改变计划。</p>
      <p class="help" v-if="!selected.plans.length">没有启用的计划</p>
      <div class="softbox" v-for="(p, i) in selected.plans" :key="i">
        <div class="between">
          <b>{{ p.name }}</b><small>{{ p.count }} 台</small>
        </div>
        <div class="between" v-for="st in p.window.stages" :key="st.time">
          <small>{{ minute(st.time) }}</small><span
            >↓ {{ rate(st.down) }}　↑ {{ rate(st.up) }}</span
          >
        </div>
        <small>{{ minute(p.window.end) }}　解除</small>
      </div>
    </Card>
  </div>
</template>
