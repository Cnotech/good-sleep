<script setup lang="ts">
import { Field, FieldLabel } from "@/components/ui/field";

import { Card } from "@/components/ui/card";

import IconAction from "@/components/IconAction.vue";

import {
  Sheet,
  SheetContent,
  SheetTitle,
  SheetTrigger,
  SheetDescription,
} from "@/components/ui/sheet";
import { TooltipProvider } from "@/components/ui/tooltip";
import { Toaster } from "@/components/ui/sonner";
import Notice from "@/components/Notice.vue";

import { toast } from "vue-sonner";
import { createReusableTemplate, useMediaQuery } from "@vueuse/core";
import { ref, watch, onMounted } from "vue";
import { useRoute } from "vue-router";
import {
  LayoutDashboard,
  MonitorSmartphone,
  SlidersHorizontal,
  Router,
  CalendarDays,
  History,
  Settings2,
  Menu,
  LogOut,
  Moon,
  Sun,
  KeyRound,
  LoaderCircle,
} from "lucide-vue-next";
import { useApp, dayLabel } from "./store";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import Night from "./components/Night.vue";
const route = useRoute(),
  s = useApp(),
  open = ref(false),
  pwd = ref(""),
  again = ref("");
const [DefineNavigation, Navigation] = createReusableTemplate();
const mobile = useMediaQuery("(max-width: 960px)");
watch(mobile, () => (open.value = false));
watch(
  () => !!s.data,
  () => (open.value = false),
);
const links = [
  ["/", "概览", LayoutDashboard],
  ["/devices", "终端设备", MonitorSmartphone],
  ["/rules", "限速规则", SlidersHorizontal],
  ["/calendar", "作息日历", CalendarDays],
  ["/routers", "路由器", Router],
  ["/events", "执行记录", History],
  ["/settings", "系统设置", Settings2],
] as const;
const dark = ref(
  localStorage.theme
    ? localStorage.theme === "dark"
    : matchMedia("(prefers-color-scheme: dark)").matches,
);
watch(
  dark,
  (v) => {
    document.documentElement.classList.toggle("dark", v);
    localStorage.theme = v ? "dark" : "light";
  },
  { immediate: true },
);
watch(
  () => route.path,
  () => {
    open.value = false;
    toast.dismiss();
  },
);
onMounted(() => {
  s.refresh();
  setInterval(() => {
    if (document.visibilityState === "visible") s.refresh();
  }, 5000);
  setInterval(() => s.ts++, 1000);
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) s.refresh();
  });
});
async function login() {
  if (!s.initialized && pwd.value !== again.value)
    return s.toast("两次输入不一致", true);
  if (
    await s.act(s.initialized ? "login" : "setup", { password: pwd.value }, "")
  ) {
    pwd.value = again.value = "";
    toast.dismiss();
  }
}
</script>
<template>
  <Toaster
    position="top-center"
    :theme="dark ? 'dark' : 'light'"
    :duration="2600"
    :visible-toasts="1"
  />
  <TooltipProvider :delay-duration="350">
    <div v-if="!s.ready" class="center">
      <LoaderCircle v-if="!s.offline" class="animate-spin" />{{
        s.offline ? "无法连接服务，正在重试…" : "正在读取配置"
      }}
    </div>
    <div v-else-if="!s.data" class="welcome">
      <Card class="panel login"
        ><form @submit.prevent="login">
          <div class="login-pic">
            <Night />
            <div class="brand"><img src="/moon.svg" alt="" /> Good Sleep</div>
          </div>
          <div class="stack p-7">
            <h1>{{ s.initialized ? "欢迎回来" : "设置管理员密码" }}</h1>
            <p class="help">
              {{
                s.initialized
                  ? "登录后管理家庭网络作息。"
                  : "首次使用，请设置至少 8 位密码，保护路由器和终端配置。"
              }}
            </p>
            <Field class="field"
              ><FieldLabel for="admin-password">管理密码</FieldLabel
              ><Input
                id="admin-password"
                type="password"
                v-model="pwd"
                required
                minlength="8"
                :autocomplete="
                  s.initialized ? 'current-password' : 'new-password'
                "
            /></Field>
            <Field class="field" v-if="!s.initialized"
              ><FieldLabel for="admin-repeat">确认密码</FieldLabel
              ><Input
                id="admin-repeat"
                type="password"
                v-model="again"
                autocomplete="new-password"
                required
                minlength="8"
            /></Field>
            <Button type="submit" :disabled="s.busy"
              ><KeyRound />{{
                s.busy ? "请稍候…" : s.initialized ? "登录" : "创建并进入"
              }}</Button
            >
          </div>
        </form></Card
      >
    </div>
    <div v-else class="shell">
      <DefineNavigation>
        <div class="brand"><img src="/moon.svg" alt="" />Good Sleep</div>
        <nav>
          <RouterLink
            v-for="([to, name, icon], i) in links"
            :key="to"
            :to="to"
            @click="open = false"
            :class="{ divided: i === 4 }"
            ><component :is="icon" :size="18" />{{ name
            }}<small v-if="i === 1" class="ml-auto">{{
              s.data!.devices.length
            }}</small
            ><small v-if="i === 4 && s.faults" class="danger ml-auto">{{
              s.faults
            }}</small></RouterLink
          >
        </nav>
        <div class="sidebottom">
          <div class="avatar">管</div>
          <div class="grow">
            <b>管理员</b>
            <p class="help">本地账户</p>
          </div>
          <IconAction label="退出登录" @click="s.act('logout', {}, '已退出')"
            ><LogOut
          /></IconAction>
        </div>
      </DefineNavigation>
      <aside v-if="!mobile"><Navigation /></aside>
      <main>
        <header>
          <Sheet v-if="mobile" v-model:open="open">
            <SheetTrigger as-child
              ><Button size="icon" variant="ghost" aria-label="展开导航"
                ><Menu /></Button
            ></SheetTrigger>
            <SheetContent
              side="left"
              class="w-[248px] gap-0 px-3 overflow-y-auto"
            >
              <SheetTitle class="sr-only">主导航</SheetTitle>
              <SheetDescription class="sr-only"
                >选择 Good Sleep 的管理页面</SheetDescription
              >
              <Navigation />
            </SheetContent>
          </Sheet>
          <h1>{{ links.find((l) => l[0] === route.path)?.[1] }}</h1>
          <div class="grow" />
          <span class="desk muted">{{ dayLabel(s.data.date) }}</span><span
            class="dotlabel"
            :class="{ warn: s.faults || s.offline }"
            >{{
              s.offline ? "连接中断" : s.faults ? "同步异常" : "服务正常"
            }}</span
          ><IconAction label="切换主题" variant="outline" @click="dark = !dark"
            ><Sun v-if="dark" /><Moon v-else
          /></IconAction>
        </header>
        <div class="page">
          <Notice v-if="s.offline"
            >无法连接服务，显示的是上次同步的数据。</Notice
          >
          <Notice v-if="s.faults && route.path != '/routers'"
            ><RouterLink to="/routers"
              >{{ s.faults }} 台路由器同步异常，查看详情 →</RouterLink
            ></Notice
          >
          <Notice v-if="s.data.today.missing || s.data.tomorrow.missing"
            ><RouterLink to="/calendar"
              >年度日历尚未发布或导入，当前按星期判断。前往纠正 →</RouterLink
            ></Notice
          >
          <RouterView />
        </div>
      </main>
    </div>
  </TooltipProvider>
</template>
