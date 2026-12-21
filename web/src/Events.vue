<script setup lang="ts">
import {
  InputGroup,
  InputGroupAddon,
  InputGroupInput,
} from "@/components/ui/input-group";

import { Card } from "@/components/ui/card";

import { Badge } from "@/components/ui/badge";

import {
  Select,
  SelectContent,
  SelectTrigger,
  SelectValue,
  SelectItem,
} from "@/components/ui/select";

import { computed, ref, onMounted } from "vue";
import { Button } from "./components/ui/button";

import { useApp, cnTime, type Log } from "./store";
import { Search, RefreshCw } from "lucide-vue-next";
const s = useApp(),
  logs = ref<Log[]>([]),
  more = ref(false),
  q = ref(""),
  kind = ref("all");
const names: Record<string, string> = {
  error: "异常",
  ok: "成功",
  info: "操作",
};
const filtered = computed(() =>
  logs.value.filter(
    (l) =>
      (kind.value === "all" || l.kind === kind.value) &&
      (l.message + l.subject).toLowerCase().includes(q.value.toLowerCase()),
  ),
);
async function load(append = false) {
  await s.task(async () => {
    const a = await s.request<Log[]>("logs", {
      before: append ? logs.value.at(-1)?.id : 0,
    });
    logs.value = append ? [...logs.value, ...a] : a;
    more.value = a.length === 100;
  });
}
onMounted(() => load());
</script>
<template>
  <div class="sectionhead">
    <div>
      <h2>执行记录</h2>
      <p class="help">北京时间 · 按时间倒序显示</p>
    </div>
    <Button variant="outline" :disabled="s.busy" @click="load()"
      ><RefreshCw />刷新</Button
    >
  </div>
  <div class="line mb-4">
    <InputGroup class="search"
      ><InputGroupInput
        type="search"
        aria-label="搜索已加载的记录"
        placeholder="搜索已加载的记录"
        v-model="q" /><InputGroupAddon><Search /></InputGroupAddon
    ></InputGroup>
    <Select v-model="kind">
      <SelectTrigger class="shrink-0" aria-label="筛选记录"
        ><SelectValue
      /></SelectTrigger>
      <SelectContent
        ><SelectItem value="all">全部类型</SelectItem>
        <SelectItem v-for="(v, k) in names" :key="k" :value="k">{{
          v
        }}</SelectItem></SelectContent
      >
    </Select>
  </div>
  <Card class="panel list">
    <article class="row event" v-for="l in filtered" :key="l.id">
      <small>{{ cnTime(l.ts).slice(0, 19).replace("T", " ") }}</small><Badge
        variant="secondary"
        class="pill"
        :class="{ danger: l.kind === 'error', green: l.kind === 'ok' }"
        >{{ names[l.kind] || l.kind }}</Badge
      ><b>{{ l.subject }}</b>
      <p>{{ l.message }}</p>
    </article>
    <div class="empty" v-if="!filtered.length">没有匹配的记录</div>
  </Card>
  <Button
    v-if="more"
    class="mt-4"
    variant="outline"
    @click="load(true)"
    :disabled="s.busy"
    >加载更早记录</Button
  >
</template>
