<script setup lang="ts">
import { Field, FieldLabel } from "@/components/ui/field";

import TimePicker from "@/components/TimePicker.vue";

import { DialogFooter } from "@/components/ui/dialog";

import { Card } from "@/components/ui/card";

import IconAction from "@/components/IconAction.vue";

import ChoiceGroup from "@/components/ChoiceGroup.vue";
import ConfirmRemoval from "@/components/ConfirmRemoval.vue";
import Notice from "@/components/Notice.vue";
import { Checkbox } from "@/components/ui/checkbox";
import { Label } from "@/components/ui/label";
import { Tabs, TabsList, TabsTrigger, TabsContent } from "@/components/ui/tabs";

import { computed, ref, watch, nextTick } from "vue";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import {
  Plus,
  Copy,
  Pencil,
  Trash2,
  SlidersHorizontal,
  X,
  CalendarRange,
  ArrowDown,
  ArrowUp,
} from "lucide-vue-next";
import Modal from "./components/Modal.vue";
import Chart from "./components/Chart.vue";
import Speed from "./components/Speed.vue";
import {
  useApp,
  copy,
  pad,
  type Plan,
  type Rule,
  type Schedule,
  type Entry,
} from "./store";
const s = useApp(),
  data = computed(() => s.data!),
  edit = ref<Rule>(),
  selected = ref<string[]>([]),
  tab = ref<"work" | "off">("work"),
  revision = ref(0),
  preview = ref<Entry[]>(),
  del = ref<Rule>();
const anchors = [
  { value: "wake", name: "起床日", description: "周日晚开始，按周一安排" },
  { value: "start", name: "开始日", description: "周日晚开始，按周日安排" },
] as const;
function bindDevice(id: string, checked: boolean | "indeterminate") {
  const ids = new Set(selected.value);
  if (checked === true) ids.add(id);
  else ids.delete(id);
  selected.value = [...ids];
}
function initial(off = false): Plan {
  return {
    stages: [
      { at: off ? "01:00" : "00:00", down: 1600000, up: null },
      { at: off ? "02:00" : "01:00", down: 160000, up: null },
    ],
    end: off ? "10:00" : "09:00",
  };
}
function start(r?: Rule, dup = false) {
  revision.value = data.value.revision;
  edit.value = r
    ? copy(r)
    : {
        id: "",
        name: "",
        description: "",
        enabled: true,
        anchor: "wake",
        same: false,
        work: initial(),
        off: initial(true),
      };
  if (dup) {
    edit.value.id = "";
    edit.value.name = edit.value.name.slice(0, 45) + " 副本";
  }
  selected.value = data.value.devices
    .filter((d) => d.data.rule === edit.value?.id)
    .map((d) => d.data.id);
  tab.value = "work";
  preview.value = undefined;
}
const plan = computed(() => edit.value?.[tab.value]);
const moving = computed(() =>
  data.value.devices.filter(
    (d) =>
      selected.value.includes(d.data.id) &&
      d.data.rule &&
      d.data.rule !== edit.value?.id,
  ),
);
function min(str: string) {
  const [h, m] = str.split(":").map(Number);
  return h * 60 + m;
}
function add() {
  const p = plan.value;
  if (!p) return;
  const last = p.stages.at(-1)!,
    a = min(last.at),
    b = (min(p.end) - a + 1440) % 1440;
  if (!Number.isFinite(b) || b < 2)
    return s.toast("请先在最后一段和解除时间之间留出空档", true);
  const next = (a + Math.min(60, Math.floor(b / 2))) % 1440;
  p.stages.push({
    at: pad(Math.floor(next / 60)) + ":" + pad(next % 60),
    down: last.down
      ? Math.max(8000, Math.floor(last.down / 16000) * 8000)
      : null,
    up: last.up,
  });
}
function chart(
  p: Plan,
  anchor: Rule["anchor"] = "start",
): Schedule | undefined {
  const a = min(p.stages[0].at);
  const offset = anchor === "wake" && min(p.end) < a ? -1440 : 0;
  const stamp = (v: string) =>
    (min(v) + (min(v) < a ? 1440 : 0) + offset) * 60 - 28800;
  const stages = p.stages.map((v) => ({ ...v, time: stamp(v.at) })),
    end = stamp(p.end);
  if (
    !stages.every((v, i) => v.time < end && (!i || v.time > stages[i - 1].time))
  )
    return;
  return { day: data.value.today, stages, end };
}
let draftVersion = 0;
watch(
  edit,
  () => {
    draftVersion++;
    preview.value = undefined;
  },
  { deep: true },
);
async function save() {
  if (
    await s.act(
      "rule",
      {
        rule: edit.value!.same ? { ...edit.value, off: null } : edit.value,
        devices: selected.value,
        revision: revision.value,
      },
      "规则已保存",
    )
  )
    edit.value = undefined;
}
const weekPanel = ref<HTMLElement>();
async function previewWeek() {
  await s.task(async () => {
    const version = draftVersion;
    const result = await s.request<Entry[]>("preview", {
      date: data.value.date,
      rule: edit.value!.same ? { ...edit.value, off: null } : edit.value,
    });
    if (version === draftVersion) preview.value = result;
  });
  await nextTick();
  weekPanel.value?.scrollIntoView({ block: "nearest" });
}
async function remove() {
  if (await s.act("delete", { kind: "rule", id: del.value!.id }, "已删除规则"))
    del.value = undefined;
}
const summary = (p: Plan | null) =>
  p
    ? p.stages[0].at + " – " + p.end + " · " + p.stages.length + " 个阶段"
    : "不限速";
const cards = computed(() =>
  data.value.rules.map((rule) => {
    const rows = [
      { label: "工作日", plan: rule.work, summary: summary(rule.work) },
      {
        label: "节假日",
        plan: rule.same ? rule.work : rule.off,
        summary: rule.same ? "沿用工作日" : summary(rule.off),
      },
    ].map(({ label, plan, summary }) => ({
      label,
      summary,
      window: plan ? chart(plan, rule.anchor) : undefined,
    }));
    // Align both days so the start time and relative limit heights are comparable.
    const windows = rows.flatMap((row) => (row.window ? [row.window] : []));
    const mini = windows.length
      ? {
          start: Math.min(...windows.map((w) => w.stages[0].time)),
          end: Math.max(...windows.map((w) => w.end)),
          peak: Math.max(
            ...windows.flatMap((w) =>
              w.stages.map((s) => Math.max(s.down ?? 0, s.up ?? 0)),
            ),
          ),
        }
      : undefined;
    return { rule, rows, mini };
  }),
);
</script>
<template>
  <div class="sectionhead">
    <div>
      <h2>
        作息规则 <small>{{ data.rules.length }}</small>
      </h2>
      <p class="help">一条规则可以关联多个终端。</p>
    </div>
    <Button @click="start()"><Plus />新建规则</Button>
  </div>
  <Card v-if="!data.rules.length" class="panel empty">
    <SlidersHorizontal />
    <h2>安排第一份作息</h2>
    <p>分别设置工作日与节假日的限速阶段。</p>
  </Card>
  <div class="cards">
    <Card
      class="panel stack"
      v-for="{ rule: r, rows, mini } in cards"
      :key="r.id"
    >
      <div class="line">
        <h3 class="grow">{{ r.name }}</h3>
        <span class="help">{{ r.enabled ? "已启用" : "已停用" }}</span><Switch
          :model-value="r.enabled"
          aria-label="启用规则"
          :disabled="s.busy"
          @update:model-value="
            (enabled) => s.act('rule', { rule: { ...r, enabled } })
          "
        />
      </div>
      <p v-if="r.description" class="help">{{ r.description }}</p>
      <div class="softbox">
        <div v-for="row in rows" :key="row.label" class="grid gap-1">
          <div class="between">
            <span>{{ row.label }}</span><b>{{ row.summary }}</b>
          </div>
          <Chart v-if="row.window" :w="row.window" :mini="mini" />
        </div>
      </div>
      <div class="line">
        <small class="grow"
          >{{ data.devices.filter((x) => x.data.rule === r.id).length }} 台终端
          · 按{{ r.anchor === "wake" ? "起床日" : "开始日" }}</small
        >
        <IconAction label="复制规则" @click="start(r, true)"
          ><Copy /></IconAction
        ><IconAction label="删除规则" @click="del = r"><Trash2 /></IconAction
        ><Button variant="outline" size="sm" @click="start(r)"
          ><Pencil />编辑</Button
        >
      </div>
    </Card>
  </div>
  <Modal
    v-if="edit"
    :title="edit.id ? '编辑规则' : '新建规则'"
    wide
    @close="edit = undefined"
  >
    <form class="stack" @submit.prevent="save">
      <div class="cols">
        <Field class="field">
          <FieldLabel for="rule-name">规则名称</FieldLabel
          ><Input
            id="rule-name"
            required
            maxlength="48"
            placeholder="例如 日常作息"
            v-model="edit.name"
          />
        </Field>
        <Field class="field">
          <FieldLabel for="rule-description">描述（选填）</FieldLabel
          ><Input
            id="rule-description"
            v-model="edit.description"
            maxlength="200"
            placeholder="说明这份计划的用途"
          />
        </Field>
      </div>
      <ChoiceGroup
        title="跨夜计划按哪一天执行"
        v-model="edit.anchor"
        :options="anchors"
      />
      <Tabs v-model="tab" class="gap-4 min-w-0">
        <TabsList class="w-full h-10" aria-label="编辑日期类型">
          <TabsTrigger value="work">工作日</TabsTrigger>
          <TabsTrigger value="off">节假日</TabsTrigger>
        </TabsList>
        <TabsContent :value="tab" :key="tab" class="stack">
          <div v-if="tab === 'off'" class="line">
            <Checkbox id="rule-same" v-model="edit.same" />
            <Label for="rule-same">沿用工作日计划</Label>
          </div>
          <template v-if="tab === 'work' || !edit.same">
            <div class="between">
              <Label for="day-enabled"
                >启用{{ tab === "work" ? "工作日" : "节假日" }}限速</Label
              ><Switch
                id="day-enabled"
                :model-value="!!plan"
                aria-label="启用此计划"
                @update:model-value="
                  (v) => {
                    if (edit) edit[tab] = v ? initial(tab === 'off') : null;
                  }
                "
              />
            </div>
            <template v-if="plan">
              <Chart v-if="chart(plan)" :w="chart(plan)!" />
              <Notice v-else> 请按先后顺序设置各阶段，最多跨一次午夜。 </Notice>
              <div class="stages">
                <div class="stage stagehead">
                  <small>时间</small><small><ArrowDown />下载</small
                  ><small><ArrowUp />上传</small>
                </div>
                <div
                  class="stage"
                  v-for="(st, i) in plan.stages"
                  :key="tab + i"
                >
                  <Field class="field">
                    <TimePicker
                      v-model="st.at"
                      :label="'第' + (i + 1) + '阶段时间'"
                    /><small v-if="st.at < plan.stages[0].at">次日</small>
                  </Field>
                  <Speed
                    v-model="st.down"
                    :label="'第' + (i + 1) + '阶段下载'"
                  /><Speed
                    v-model="st.up"
                    :label="'第' + (i + 1) + '阶段上传'"
                  />
                  <Button
                    type="button"
                    size="icon"
                    variant="ghost"
                    aria-label="删除阶段"
                    :disabled="plan.stages.length === 1"
                    @click="plan.stages.splice(i, 1)"
                    ><X
                  /></Button>
                </div>
              </div>
              <p class="help">
                留空表示不限速，至少限制一个方向。切换单位会换算数值。最低 1
                KB/s。
              </p>
              <div class="between flex-wrap">
                <Button
                  type="button"
                  variant="outline"
                  :disabled="plan.stages.length >= 24"
                  @click="add"
                  ><Plus />添加阶段</Button
                >
                <div class="line">
                  <Label for="end-time"
                    >解除时间
                    {{ plan.end < plan.stages[0].at ? "（次日）" : "" }}</Label
                  >
                  <TimePicker
                    id="end-time"
                    label="解除时间"
                    v-model="plan.end"
                  />
                </div>
              </div>
            </template>
          </template>
        </TabsContent>
      </Tabs>
      <div class="between">
        <b>关联终端</b><span class="help">已选 {{ selected.length }} 台</span>
      </div>
      <div v-if="data.devices.length" class="choices">
        <div class="line" v-for="r in data.devices" :key="r.data.id">
          <Checkbox
            :id="'bind-' + r.data.id"
            :model-value="selected.includes(r.data.id)"
            @update:model-value="(v) => bindDevice(r.data.id, v)"
          />
          <Label
            :for="'bind-' + r.data.id"
            class="grow leading-normal flex-wrap"
            >{{ r.data.name
            }}<small>{{ s.router(r.data.router)?.name }}</small></Label
          >
        </div>
      </div>
      <p class="help" v-else>可以先保存规则，添加终端时再关联。</p>
      <Notice v-if="moving.length">
        保存将替换
        {{ moving.map((v) => v.data.name).join("、") }} 原来绑定的规则。
      </Notice>
      <div class="line">
        <Switch id="rule-enabled" v-model="edit.enabled" /><Label
          for="rule-enabled"
          >启用规则</Label
        >
      </div>
      <div ref="weekPanel" v-if="preview" class="softbox week-panel">
        <b>未来七天 · 按{{ edit.anchor === "wake" ? "起床日" : "开始日" }}</b>
        <Chart :week="preview" />
      </div>
      <DialogFooter class="actions flex-row">
        <Button
          type="button"
          variant="outline"
          :disabled="s.busy"
          @click="previewWeek"
          ><CalendarRange />预览七天</Button
        ><span class="grow" /><Button
          type="button"
          variant="ghost"
          @click="edit = undefined"
          >取消</Button
        ><Button type="submit" :disabled="s.busy">保存规则</Button>
      </DialogFooter>
    </form></Modal
  >
  <ConfirmRemoval
    v-if="del"
    title="删除规则"
    action="确认删除"
    @close="del = undefined"
    @confirm="remove"
    >确认删除「{{ del.name }}」？已绑定的规则需先解除关联。</ConfirmRemoval
  >
</template>
