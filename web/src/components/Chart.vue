<script setup lang="ts">
import { computed, ref, useId } from "vue";
import { useElementSize } from "@vueuse/core";
import { Tabs, TabsList, TabsTrigger, TabsContent } from "@/components/ui/tabs";
import { hm, minute, rate, dayLabel, type Entry, type Schedule } from "@/store";

const p = defineProps<{
  w?: Schedule;
  week?: Entry[];
  timeline?: Schedule[];
  now?: number;
  pass?: number | null;
  mini?: { start: number; end: number; peak: number };
}>();
const id = "chart" + useId();
const hover = ref<number | null>(null);
const plot = ref<HTMLElement>();
const { width } = useElementSize(plot);
const HOUR = 3600;
const DAY = 24 * HOUR;
const selectedDay = ref(0);
const plans = computed(
  () =>
    p.week?.flatMap((e) => e.plans.map((plan) => plan.window)) ??
    p.timeline ??
    (p.w ? [p.w] : []),
);
const detail = computed(() =>
  p.week ? p.week[selectedDay.value]?.plans[0]?.window : p.w,
);
const midnight = (date: string) => Date.parse(date + "T00:00:00+08:00") / 1000;
const range = computed(() => {
  if (p.week?.length) {
    // All seven columns use the same 24-hour window relative to each
    // anchor date. Include the previous evening for wake-day plans.
    const first = Math.min(
      ...plans.value.map((w) => w.stages[0].time - midnight(w.day.date)),
    );
    const last = Math.max(
      ...plans.value.map((w) => w.end - midnight(w.day.date)),
    );
    const offset = plans.value.length ? (first + last - DAY) / 2 : 0;
    const a = midnight(p.week[0].day.date) + offset;
    return { a, b: a + p.week.length * DAY };
  }
  if (p.now != null) return { a: p.now - 8 * HOUR, b: p.now + 16 * HOUR };
  if (p.mini) {
    const { start, end } = p.mini;
    const margin = (end - start) * 0.055;
    return { a: start - margin, b: end + margin };
  }
  // The rule editor always previews a full plan, independent of the clock.
  if (!p.w) return { a: 0, b: DAY };
  const a = p.w.stages[0].time,
    b = p.w.end;
  const margin = Math.max(1200, (b - a) * 0.115);
  return { a: a - margin, b: b + margin };
});
const x = (t: number) =>
  (100 * (t - range.value.a)) / (range.value.b - range.value.a);
const split = computed(() => (p.now == null ? 0 : x(p.now)));
const windows = computed(() =>
  plans.value.filter(
    (w) => w.end > range.value.a && w.stages[0].time <= range.value.b,
  ),
);
const points = computed(() => windows.value.flatMap((w) => w.stages));
const visible = computed(() =>
  points.value.filter(
    (s) => s.time >= range.value.a && s.time <= range.value.b,
  ),
);
const hasUp = computed(() => points.value.some((s) => s.up));
const hasDown = computed(
  () => !hasUp.value || points.value.some((s) => s.down),
);
// A display reference only. Unlimited stays null in schedules and tooltips.
const MB = 8_000_000;
const DEFAULT_REFERENCE = 10 * MB;
const axis = computed(() => {
  if (p.mini)
    return { scale: p.mini.peak * 1.4, ticks: [{ value: 0, label: "0" }] };
  const peak = Math.max(
    0,
    ...(points.value.length ? points.value : (p.w?.stages ?? [])).map((s) =>
      Math.max(s.down ?? 0, s.up ?? 0),
    ),
  );
  // Five equal intervals. Leave room above high limits without assigning
  // a numeric label to the unlimited line.
  const step =
    peak < DEFAULT_REFERENCE
      ? DEFAULT_REFERENCE / 5
      : Math.ceil(peak / (4 * MB)) * MB;
  return {
    scale: 5 * step,
    ticks: [4, 3, 2, 1, 0].map((i) => ({
      value: i * step,
      label: i ? (i * step) / MB + " MB/s" : "0",
    })),
  };
});
const y = (n: number | null) =>
  94 - 84 * ((n ?? axis.value.scale) / axis.value.scale);
function path(k: "up" | "down") {
  // Keep the part of a stage before the left edge so an ongoing limit
  // remains at its true height as the SVG viewport scrolls past its start.
  return (
    "M0 " +
    y(null) +
    windows.value
      .map(
        (w) =>
          w.stages.map((s) => " H" + x(s.time) + " V" + y(s[k])).join("") +
          " H" +
          x(w.end) +
          " V" +
          y(null),
      )
      .join("") +
    " H100"
  );
}
const down = computed(() => path("down"));
const up = computed(() => path("up"));
const area = computed(
  () => (hasDown.value ? down.value : up.value) + " V100 H0 Z",
);
const ticks = computed(() => {
  if (p.mini || p.week || !p.w) return [];
  const px = width.value || 300;
  const arr: number[] = [];
  if (p.now != null) {
    const step = (px >= 540 ? 2 : px >= 375 ? 3 : 4) * HOUR;
    // Align to whole hours in China, independent of the browser timezone.
    const start =
      Math.ceil((range.value.a + 8 * HOUR) / step) * step - 8 * HOUR;
    for (let t = start; t < range.value.b; t += step) {
      const left = (x(t) * px) / 100;
      if (
        left >= 16 &&
        left <= px - 16 &&
        Math.abs(left - (split.value * px) / 100) > 46
      )
        arr.push(t);
    }
    return arr;
  }
  const gap = 3800 / px;
  for (const s of p.w.stages) {
    const last = arr.at(-1);
    if (
      (last == null || x(s.time) - x(last) > gap) &&
      x(p.w.end) - x(s.time) > gap
    )
      arr.push(s.time);
  }
  return [...arr, p.w.end];
});
const selected = computed(() =>
  hover.value == null
    ? null
    : Math.round(
        range.value.a + ((range.value.b - range.value.a) * hover.value) / 100,
      ),
);
const stage = computed(() => {
  const t = selected.value;
  if (t == null) return;
  const w = windows.value.find((w) => w.stages[0].time <= t && t < w.end);
  return w?.stages.filter((s) => s.time <= t).at(-1);
});
function position(e: MouseEvent) {
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
  return Math.min(1, Math.max(0, (e.clientX - r.x) / r.width));
}
function chooseDay(e: MouseEvent) {
  if (!p.week?.length) return;
  selectedDay.value = Math.min(
    p.week.length - 1,
    Math.floor(position(e) * p.week.length),
  );
}
function move(e: PointerEvent) {
  hover.value = 100 * position(e);
}
// Editor-only times are offsets from midnight, not actual calendar dates.
function pointLabel(t: number) {
  if (p.week || p.now != null) return minute(t);
  return (t < -8 * HOUR ? "前日 " : t >= 16 * HOUR ? "次日 " : "") + hm(t);
}
function relativeTime(t: number, date: string) {
  const day = Math.floor((t - midnight(date)) / DAY);
  return (day < 0 ? "前日 " : day > 0 ? "次日 " : "") + hm(t);
}
</script>
<template>
  <div class="plot" :class="{ weekly: week, 'mini-plot': mini }">
    <div class="axes">
      <div v-if="!mini" class="y-axis">
        <span :style="{ top: y(null) + '%' }">不限速</span>
        <span
          v-for="tick in axis.ticks"
          :key="tick.value"
          :style="{ top: y(tick.value) + '%' }"
          >{{ tick.label }}</span
        >
      </div>
      <div
        ref="plot"
        class="plotgrid"
        :class="{ live: now != null }"
        @pointermove="move"
        @pointerdown="move"
        @click="chooseDay"
        @pointerleave="hover = null"
      >
        <svg
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
          aria-hidden="true"
        >
          <template v-if="week">
            <rect
              :x="(100 * selectedDay) / week.length"
              :width="100 / week.length"
              height="100"
              fill="var(--tint)"
            />
            <path
              v-for="i in week.length - 1"
              :key="i"
              :d="'M' + (100 * i) / week.length + ' 0V100'"
              stroke="var(--border)"
              vector-effect="non-scaling-stroke"
            />
          </template>
          <defs>
            <clipPath :id="id + '-past'">
              <rect :width="split" height="100" />
            </clipPath>
            <clipPath :id="id + '-future'">
              <rect :x="split" :width="100 - split" height="100" />
            </clipPath>
            <linearGradient
              v-for="side in ['past', 'future']"
              :key="side"
              :id="id + '-fill-' + side"
              x2="0"
              y2="1"
            >
              <stop
                :stop-color="
                  side === 'past'
                    ? 'var(--history)'
                    : hasDown
                      ? 'var(--chart)'
                      : 'var(--teal)'
                "
                stop-opacity=".17"
              />
              <stop offset="1" stop-opacity="0" />
            </linearGradient>
          </defs>
          <path
            :d="
              [null, ...axis.ticks.map((t) => t.value)]
                .map((v) => 'M0 ' + y(v) + 'H100')
                .join(' ')
            "
            stroke="var(--border)"
            stroke-dasharray="3 4"
            vector-effect="non-scaling-stroke"
          />
          <g
            v-for="side in now == null ? ['future'] : ['past', 'future']"
            :key="side"
            :class="side"
            :clip-path="'url(#' + id + '-' + side + ')'"
          >
            <path :d="area" :fill="'url(#' + id + '-fill-' + side + ')'" />
            <path
              v-if="hasDown"
              :d="down"
              fill="none"
              stroke="var(--chart)"
              stroke-width="2.3"
              vector-effect="non-scaling-stroke"
              stroke-linejoin="round"
            />
            <path
              v-if="hasUp"
              :d="up"
              fill="none"
              stroke="var(--teal)"
              stroke-width="2.4"
              :stroke-dasharray="hasDown ? '6 4' : 'none'"
              vector-effect="non-scaling-stroke"
            />
          </g>
        </svg>
        <span
          v-for="t in ticks"
          :key="t"
          class="tick"
          :style="{ left: x(t) + '%' }"
          >{{ hm(t) }}</span
        >
        <i
          v-for="s in week ? [] : visible"
          :key="s.time"
          class="point"
          :class="{ past: now != null && s.time < now, upload: !hasDown }"
          :style="{
            left: x(s.time) + '%',
            top: y(hasDown ? s.down : s.up) + '%',
          }"
        />
        <div
          v-if="pass && now && pass > now"
          class="release"
          :style="{ left: split + '%', width: x(pass) - split + '%' }"
        />
        <div
          v-if="now != null"
          class="now"
          :style="{ left: split + '%' }"
          :aria-label="'现在 ' + hm(now)"
        >
          <small>{{ hm(now) }}</small>
        </div>
        <div
          v-if="hover != null"
          class="cursor"
          :style="{ left: hover + '%' }"
        />
        <div
          v-if="selected != null"
          class="tip"
          :style="{
            left: hover + '%',
            transform: 'translateX(-' + hover + '%)',
          }"
        >
          {{ pointLabel(selected) }}<br />{{
            stage
              ? "↓ " + rate(stage.down) + " · ↑ " + rate(stage.up)
              : "不限速"
          }}
        </div>
      </div>
    </div>
    <Tabs v-if="week" v-model="selectedDay" class="gap-3 min-w-0">
      <TabsList class="days" aria-label="选择预览日期">
        <TabsTrigger
          v-for="({ day }, i) in week"
          :key="day.date"
          :value="i"
          :aria-label="dayLabel(day.date) + (day.off ? ' 节假日' : ' 工作日')"
        >
          <b
            ><span class="day-month">{{ day.date.slice(5, 7) }}/</span
            >{{ day.date.slice(8) }}</b
          >
          <small :class="{ holiday: day.off }"
            ><span class="day-type">{{ day.off ? "节假日" : "工作日" }}</span
            ><span class="weekday">{{
              dayLabel(day.date).slice(-2)
            }}</span></small
          >
        </TabsTrigger>
      </TabsList>
      <TabsContent :value="selectedDay" :key="selectedDay" class="help">
        {{ dayLabel(week[selectedDay].day.date) }} ·
        {{ week[selectedDay].day.off ? "节假日" : "工作日" }}
        <span v-if="!detail"> · 全天不限速</span>
      </TabsContent>
    </Tabs>
    <div v-if="detail" :class="mini ? 'sr-only' : 'legend'">
      <span
        v-for="(s, i) in detail.stages"
        :key="s.time"
        :class="{
          past:
            now != null && (detail.stages[i + 1]?.time ?? detail.end) <= now,
        }"
      >
        <b>{{ week ? relativeTime(s.time, detail.day.date) : hm(s.time) }}</b>
        <em v-if="s.down">↓ {{ rate(s.down) }}</em>
        <em v-if="s.up" class="up">↑ {{ rate(s.up) }}</em></span
      >
      <span
        ><b>{{
          week ? relativeTime(detail.end, detail.day.date) : hm(detail.end)
        }}</b>
        解除</span
      >
    </div>
  </div>
</template>
<style scoped>
.mini-plot .axes {
  display: block;
}
.mini-plot .plotgrid {
  height: 40px;
  margin: 0;
}
.mini-plot .point {
  width: 6px;
  height: 6px;
  margin-top: -3px;
  border-width: 1.5px;
}
.mini-plot .tip {
  top: auto;
  bottom: 100%;
  z-index: 1;
}
</style>
