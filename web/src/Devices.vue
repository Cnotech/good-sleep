<script setup lang="ts">
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@/components/ui/input-group";

import { Field, FieldLabel } from "@/components/ui/field";

import { DialogFooter } from "@/components/ui/dialog";

import { Card } from "@/components/ui/card";

import IconAction from "@/components/IconAction.vue";

import {
  Select,
  SelectContent,
  SelectTrigger,
  SelectValue,
  SelectItem,
} from "@/components/ui/select";

import ConfirmRemoval from "@/components/ConfirmRemoval.vue";

import { ref, computed } from "vue";
import { Button } from "./components/ui/button";
import { Input } from "./components/ui/input";
import { useApp, copy, rate, type Device, type Found } from "./store";
import {
  Search,
  Plus,
  Pencil,
  Trash2,
  RefreshCw,
  MonitorSmartphone,
  Gauge,
} from "lucide-vue-next";
import DeviceIcon from "./components/DeviceIcon.vue";
import LimitTest from "./components/LimitTest.vue";
import Modal from "./components/Modal.vue";
const s = useApp(),
  data = computed(() => s.data!),
  edit = ref<Device>(),
  testing = ref<Device>(),
  del = ref<Device>(),
  keyword = ref(""),
  rev = ref(0);
const types = {
  phone: "手机",
  tablet: "平板",
  laptop: "笔记本",
  desktop: "台式机",
  tv: "电视",
  game: "游戏机",
  other: "其他",
};
const clients = computed(
  () => s.status(edit.value?.router || "")?.report.clients ?? [],
);
const rows = computed(() =>
  data.value.devices.filter((r) =>
    [r.data.name, r.data.mac, find(r.data)?.ip].some((t) =>
      t?.toLowerCase().includes(keyword.value.toLowerCase()),
    ),
  ),
);
const find = (d: Device) =>
  s.status(d.router)?.report.clients.find((c) => c.mac === d.mac);
const duplicate = (mac: string) =>
  data.value.devices.some(
    (r) =>
      r.data.router === edit.value?.router &&
      r.data.mac === mac &&
      r.data.id !== edit.value?.id,
  );
function start(d?: Device) {
  rev.value = data.value.revision;
  edit.value = d
    ? copy(d)
    : {
        id: "",
        name: "",
        mac: "",
        router: data.value.routers[0].id,
        rule: null,
        icon: "phone",
      };
}
function select(c: Found) {
  if (!edit.value) return;
  edit.value.mac = c.mac;
  if (!edit.value.id) {
    edit.value.name = c.name || c.mac;
    edit.value.icon = /tv|电视/i.test(c.name)
      ? "tv"
      : /pad/i.test(c.name)
        ? "tablet"
        : /book|pc/i.test(c.name)
          ? "laptop"
          : "phone";
  }
}
async function save() {
  if (
    await s.act(
      "device",
      { device: edit.value, revision: rev.value },
      "终端已保存",
    )
  )
    edit.value = undefined;
}
async function remove() {
  if (
    await s.act("delete", { kind: "device", id: del.value!.id }, "已移除终端")
  )
    del.value = undefined;
}
</script>
<template>
  <div class="sectionhead">
    <div>
      <h2>
        已管理的终端 <small>{{ data.devices.length }}</small>
      </h2>
      <p class="help">通过路由器和 MAC 地址识别终端。</p>
    </div>
    <Button v-if="data.routers.length" @click="start()"
      ><Plus />添加终端</Button
    >
  </div>
  <Card class="panel empty" v-if="!data.devices.length">
    <MonitorSmartphone />
    <h2>{{ data.routers.length ? "还没有管理终端" : "请先添加路由器" }}</h2>
    <p>终端绑定一条规则后，将自动执行对应的作息计划。</p>
    <Button as-child v-if="!data.routers.length"
      ><RouterLink to="/routers">管理路由器</RouterLink></Button
    >
  </Card>
  <template v-else>
    <InputGroup class="search"
      ><InputGroupInput
        type="search"
        aria-label="搜索名称、MAC 或 IP 地址"
        placeholder="搜索名称、MAC 或 IP 地址"
        v-model="keyword" /><InputGroupAddon><Search /></InputGroupAddon
    ></InputGroup>
    <Card class="panel list">
      <div class="device row" v-for="row in rows" :key="row.data.id">
        <div class="line">
          <DeviceIcon :icon="row.data.icon" />
          <div>
            <h3>{{ row.data.name }}</h3>
            <small
              >{{ s.router(row.data.router)?.name }} ·
              <template v-if="s.port(row.data)"
                >{{ s.port(row.data) }} ·
              </template>
              {{
                s.status(row.data.router)?.error
                  ? "状态未知"
                  : find(row.data)?.online
                    ? "在线"
                    : "未确认在线"
              }}</small
            >
          </div>
        </div>
        <div>
          <span class="mono">{{ row.data.mac }}</span>
          <p class="help" :title="find(row.data)?.ipv6">
            {{ find(row.data)?.ip || find(row.data)?.ipv6 || "暂无地址" }}
          </p>
        </div>
        <div>
          <b>{{ s.rule(row.data.rule)?.name || "未绑定规则" }}</b>
          <p v-if="s.portMismatch(row.data)" class="text-xs text-[var(--red)]">
            {{ s.portMismatch(row.data) }}
          </p>
          <p v-else-if="row.testing && row.desired" class="help">
            {{ s.pending(row) ? "测试同步中" : "测试" }} ↓
            {{ rate(row.desired.down) }} ↑ {{ rate(row.desired.up) }}
          </p>
          <p v-else class="help">
            {{
              row.pass
                ? "临时放行"
                : row.desired
                  ? "计划 ↓ " +
                    rate(row.desired.down) +
                    " ↑ " +
                    rate(row.desired.up)
                  : "计划不限速"
            }}
          </p>
        </div>
        <div class="line justify-end">
          <Button
            variant="outline"
            size="sm"
            :disabled="row.testing"
            @click="testing = row.data"
            ><Gauge />{{ row.testing ? "测试中" : "测试" }}</Button
          >
          <Button variant="outline" size="sm" @click="start(row.data)"
            ><Pencil />编辑</Button
          ><IconAction label="移除终端" @click="del = row.data"
            ><Trash2
          /></IconAction>
        </div>
      </div>
      <p v-if="!rows.length" class="help p-6">未找到匹配的终端</p>
    </Card></template
  >
  <LimitTest v-if="testing" :device="testing" @close="testing = undefined" />
  <Modal
    v-if="edit"
    :title="edit.id ? '编辑终端' : '添加终端'"
    @close="edit = undefined"
  >
    <form class="stack" @submit.prevent="save">
      <Field class="field">
        <FieldLabel for="device-router">所属路由器</FieldLabel>
        <Select v-model="edit.router" @update:model-value="edit.mac = ''">
          <SelectTrigger id="device-router" class="w-full"
            ><SelectValue
          /></SelectTrigger>
          <SelectContent
            ><SelectItem v-for="r in data.routers" :key="r.id" :value="r.id">{{
              r.name
            }}</SelectItem></SelectContent
          >
        </Select>
      </Field>
      <div class="between">
        <b>已发现的终端</b
        ><Button
          type="button"
          variant="ghost"
          size="sm"
          :disabled="s.busy"
          @click="s.act('refresh', { id: edit.router }, '正在刷新设备列表')"
          ><RefreshCw />刷新</Button
        >
      </div>
      <div class="picker" v-if="clients.length">
        <Button
          variant="ghost"
          :aria-pressed="edit.mac === c.mac"
          type="button"
          v-for="c in clients"
          :key="c.mac"
          :class="{ picked: edit.mac === c.mac }"
          :disabled="duplicate(c.mac)"
          @click="select(c)"
        >
          <span
            >{{ c.name || c.mac
            }}<small class="ml-2 inline-block" v-if="c.name">
              {{ c.mac }}</small
            ></span
          ><small>{{ duplicate(c.mac) ? "已添加" : c.ip || c.ipv6 }}</small>
        </Button>
      </div>
      <p v-else class="help">暂无发现结果，可以手动输入 MAC 地址。</p>
      <Field class="field">
        <FieldLabel for="device-mac">MAC 地址</FieldLabel
        ><Input
          id="device-mac"
          placeholder="AA:BB:CC:DD:EE:FF"
          required
          v-model="edit.mac"
        />
      </Field>
      <div class="cols">
        <Field class="field">
          <FieldLabel for="device-name">显示名称</FieldLabel
          ><Input
            id="device-name"
            v-model="edit.name"
            maxlength="48"
            required
          />
        </Field>
        <Field class="field">
          <FieldLabel for="device-icon">设备图标</FieldLabel>
          <Select v-model="edit.icon">
            <SelectTrigger id="device-icon" class="w-full"
              ><SelectValue
            /></SelectTrigger>
            <SelectContent
              ><SelectItem v-for="(v, k) in types" :key="k" :value="k"
                ><DeviceIcon :icon="k" class="mini-icon" />{{ v }}</SelectItem
              ></SelectContent
            >
          </Select>
        </Field>
      </div>
      <Field class="field">
        <FieldLabel for="device-rule">关联规则</FieldLabel>
        <Select
          :model-value="edit.rule ?? 'none'"
          @update:model-value="
            (v) => {
              if (edit && typeof v === 'string')
                edit.rule = v === 'none' ? null : v;
            }
          "
        >
          <SelectTrigger id="device-rule" class="w-full"
            ><SelectValue
          /></SelectTrigger>
          <SelectContent>
            <SelectItem value="none">暂不绑定</SelectItem>
            <SelectItem v-for="r in data.rules" :key="r.id" :value="r.id"
              >{{ r.name }}{{ r.enabled ? "" : "（已停用）" }}</SelectItem
            >
          </SelectContent>
        </Select>
      </Field>
      <p class="help">
        设备更换随机 MAC
        时，可在此重新选择或手动纠正。更换绑定会结束原有临时放行。
      </p>
      <DialogFooter class="actions flex-row">
        <Button type="button" variant="ghost" @click="edit = undefined"
          >取消</Button
        ><Button type="submit" :disabled="s.busy">保存终端</Button>
      </DialogFooter>
    </form></Modal
  >
  <ConfirmRemoval
    v-if="del"
    title="移除终端"
    action="确认移除"
    @close="del = undefined"
    @confirm="remove"
    >移除「{{ del.name }}」后将撤销它的限速，并停止管理。</ConfirmRemoval
  >
</template>
