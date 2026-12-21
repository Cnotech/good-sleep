<script setup lang="ts">
import { Field, FieldLabel } from "@/components/ui/field";

import { Card } from "@/components/ui/card";

import Notice from "@/components/Notice.vue";

import { Label } from "@/components/ui/label";

import { computed, ref } from "vue";
import { Button } from "./components/ui/button";
import { Input } from "./components/ui/input";
import { Switch } from "./components/ui/switch";
import Modal from "./components/Modal.vue";
import { useApp, minute } from "./store";
import {
  CalendarDays,
  KeyRound,
  HardDrive,
  Clock3,
  RefreshCw,
  Download,
  Upload,
} from "lucide-vue-next";
const s = useApp(),
  d = computed(() => s.data!),
  mode = ref(""),
  pwd = ref(""),
  next = ref(""),
  confirm = ref(""),
  file = ref<File>();
function open(name = "") {
  mode.value = name;
  pwd.value = next.value = confirm.value = "";
  file.value = undefined;
}
async function submit() {
  if (
    ["修改密码", "导出备份"].includes(mode.value) &&
    confirm.value !== next.value
  )
    return s.toast("两次输入不一致", true);
  if (file.value && file.value.size > 16000000)
    return s.toast("文件过大", true);
  const success = await s.task(async () => {
    switch (mode.value) {
      case "修改密码":
        await s.request("password", { password: pwd.value, new: next.value });
        break;
      case "导出备份": {
        const v = await s.request<{ file: string }>("export", {
          password: next.value,
        });
        const a = document.createElement("a");
        a.href = URL.createObjectURL(
          new Blob([v.file], { type: "application/octet-stream" }),
        );
        a.download = "good-sleep-" + d.value.date + ".gs";
        a.click();
        setTimeout(() => URL.revokeObjectURL(a.href), 5000);
        break;
      }
      case "恢复备份":
        await s.request("restore", {
          password: pwd.value,
          file: await file.value!.text(),
        });
        break;
      case "导入日历":
        await s.request("year", { year: JSON.parse(await file.value!.text()) });
        break;
    }
    await s.refresh();
  }, mode.value + "成功");
  if (success) open();
}
</script>
<template>
  <div class="sectionhead">
    <div>
      <h2>服务偏好</h2>
      <p class="help">设置将保存在运行 Good Sleep 的主机上。</p>
    </div>
  </div>
  <div class="cards">
    <Card class="panel stack">
      <h3 class="line"><CalendarDays />年度日历</h3>
      <p class="help">
        已有 {{ d.years.join("、") }} 年数据。来自 holiday-cn，手动修正优先。
      </p>
      <div class="between">
        <Label for="auto-update">每周自动检查更新</Label
        ><Switch
          id="auto-update"
          :model-value="d.auto_update"
          aria-label="自动更新"
          :disabled="s.busy"
          @update:model-value="(v) => s.act('settings', { auto_update: v })"
        />
      </div>
      <p class="help">
        {{ d.updated ? "上次更新 " + minute(d.updated) : "正在使用本地数据" }}
      </p>
      <Notice v-if="d.error">{{ d.error }}</Notice>
      <div class="line flex-wrap">
        <Button
          variant="outline"
          :disabled="s.busy"
          @click="
            s.task(async () => {
              try {
                await s.request('update');
              } finally {
                await s.refresh();
              }
            }, '日历已更新')
          "
          ><RefreshCw
            :class="{ 'animate-spin': s.busy && !mode }"
          />立即更新</Button
        ><Button variant="outline" @click="open('导入日历')"
          ><Upload />导入日历</Button
        >
      </div>
    </Card>
    <Card class="panel stack">
      <h3 class="line"><HardDrive />加密备份</h3>
      <p class="help">
        包含路由器凭据、规则、终端与日历。管理员密码和记录不会导出。请妥善保存备份口令。
      </p>
      <p class="help">仅在没有路由器和规则时可恢复。恢复后将按当前时间执行。</p>
      <div class="line flex-wrap">
        <Button variant="outline" @click="open('导出备份')"
          ><Download />导出备份</Button
        ><Button
          variant="outline"
          :disabled="!!d.routers.length || !!d.rules.length"
          @click="open('恢复备份')"
          ><Upload />恢复备份</Button
        >
      </div>
    </Card>
    <Card class="panel stack">
      <h3 class="line"><KeyRound />管理员账户</h3>
      <p class="help">修改密码后，其他会话将自动退出。</p>
      <div>
        <Button variant="outline" @click="open('修改密码')">修改密码</Button>
      </div>
    </Card>
    <Card class="panel stack">
      <h3 class="line"><Clock3 />关于 Good Sleep</h3>
      <p>版本 0.1.0 · 北京时间 UTC+8</p>
      <p class="help">
        请保持服务主机常开、时间准确。服务中断后，OpenWrt
        上的临时队列将在租期结束后自动清理。
      </p>
    </Card>
  </div>
  <Modal v-if="mode" :title="mode" @close="open()"
    ><form class="stack" @submit.prevent="submit">
      <p v-if="mode === '导入日历'" class="help">
        选择 holiday-cn 年度 JSON 文件。将替换该年数据并保留手动修正。
      </p>
      <Notice v-if="mode === '恢复备份'">
        仅恢复可信来源的备份，原有日历和设置会被替换。
      </Notice>
      <Field class="field" v-if="mode === '恢复备份' || mode === '导入日历'"
        ><FieldLabel for="import-file">选择文件</FieldLabel
        ><Input
          id="import-file"
          required
          type="file"
          :accept="mode === '导入日历' ? '.json' : '.gs'"
          @change="file = ($event.target as HTMLInputElement).files?.[0]"
      /></Field>
      <Field class="field" v-if="mode === '修改密码' || mode === '恢复备份'"
        ><FieldLabel for="account-password">{{
          mode === "修改密码" ? "当前密码" : "备份口令"
        }}</FieldLabel
        ><Input
          id="account-password"
          v-model="pwd"
          type="password"
          autocomplete="current-password"
          required
      /></Field>
      <template v-if="mode === '修改密码' || mode === '导出备份'">
        <Field class="field"
          ><FieldLabel for="next-password"
            >{{ mode === "修改密码" ? "新密码" : "备份口令" }}（至少 8
            位）</FieldLabel
          ><Input
            id="next-password"
            type="password"
            v-model="next"
            required
            minlength="8"
            autocomplete="new-password"
        /></Field>
        <Field class="field"
          ><FieldLabel for="confirm-password">再次输入</FieldLabel
          ><Input
            id="confirm-password"
            type="password"
            v-model="confirm"
            required
            minlength="8"
            autocomplete="new-password" /></Field
      ></template>
      <Button type="submit" :disabled="s.busy">确认{{ mode }}</Button>
    </form></Modal
  >
</template>
