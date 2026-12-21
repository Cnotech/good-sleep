<script setup lang="ts">
import {
  Combobox,
  ComboboxAnchor,
  ComboboxInput,
  ComboboxList,
  ComboboxTrigger,
  ComboboxItem,
  ComboboxViewport,
  ComboboxEmpty,
} from "@/components/ui/combobox";

import { Field, FieldLabel } from "@/components/ui/field";

import { DialogFooter } from "@/components/ui/dialog";

import { Card } from "@/components/ui/card";

import IconAction from "@/components/IconAction.vue";

import Notice from "@/components/Notice.vue";

import { Badge } from "@/components/ui/badge";

import ChoiceGroup from "@/components/ChoiceGroup.vue";
import { Textarea } from "@/components/ui/textarea";

import ConfirmRemoval from "@/components/ConfirmRemoval.vue";

import { ref, computed } from "vue";
import { Button } from "./components/ui/button";
import { Input } from "./components/ui/input";
import {
  useApp,
  copy,
  minute,
  isUplink,
  type Router,
  type Report,
} from "./store";
import RouterInterfaces from "./components/RouterInterfaces.vue";
import {
  ChevronDown,
  Plus,
  Pencil,
  Trash2,
  RefreshCw,
  Router as RouterIcon,
  Check,
  ArrowRight,
  LoaderCircle,
} from "lucide-vue-next";
import Modal from "./components/Modal.vue";
const s = useApp(),
  data = computed(() => s.data!),
  edit = ref<Router>(),
  lan = ref<Router>(),
  del = ref<Router>(),
  report = ref<Report>(),
  secret = ref(""),
  step = ref(1),
  rev = ref(0);
const interfaces = computed(
  () =>
    report.value?.interfaces ??
    s.status(edit.value?.id ?? "")?.report.interfaces ??
    [],
);
const currentReport = computed(
  () => lan.value && s.status(lan.value.id)?.report,
);
const bound = computed(() =>
  data.value.devices.filter((row) => row.data.router === lan.value?.id),
);
const portOptions = computed(() =>
  (currentReport.value?.interfaces ?? []).map((port) => {
    const matches = bound.value.filter((row) => s.port(row.data) === port);
    const names = matches
      .slice(0, 2)
      .map((row) => row.data.name)
      .join("、");
    return {
      value: port,
      name: port,
      description: names
        ? names + (matches.length > 2 ? " 等 " + matches.length + " 台" : "")
        : port === s.router(lan.value!.id)?.interface
          ? "当前接口"
          : "",
    };
  }),
);
const conflicting = computed(() =>
  bound.value.filter((row) => {
    const port = s.port(row.data);
    return port && port !== lan.value?.interface;
  }),
);
function configureLan(r: Router) {
  lan.value = copy(r);
  rev.value = data.value.revision;
}
async function saveLan() {
  if (!lan.value) return;
  const { id, interface: port } = lan.value;
  if (
    await s.act(
      "router_interface",
      { id, interface: port, revision: rev.value },
      "LAN 限速接口已切换至 " + port,
    )
  ) {
    lan.value = undefined;
  }
}
function start(r?: Router) {
  edit.value = r
    ? copy(r)
    : {
        id: "",
        kind: "openwrt",
        name: "主路由",
        host: "192.168.1.1",
        port: 22,
        user: "root",
        auth: "key",
        interface: "eth0",
        fingerprint: "",
      };
  step.value = 1;
  secret.value = "";
  report.value = undefined;
  rev.value = data.value.revision;
}
async function advance() {
  const router = edit.value!;
  if (step.value === 1) {
    await s.task(async () => {
      const res = await s.request<{ fingerprint: string }>("fingerprint", {
        router,
      });
      if (router.fingerprint && router.fingerprint !== res.fingerprint) {
        s.toast("指纹与上次不同，请核实后再继续", true);
      }
      router.fingerprint = res.fingerprint;
      step.value = 2;
    });
  } else if (step.value === 2) {
    await s.task(async () => {
      const res = await s.request<{ report: Report }>("inspect", {
        router,
        secret: secret.value,
      });
      report.value = res.report;
      step.value = 3;
    });
  } else if (
    await s.act(
      "router",
      { router, secret: secret.value, revision: rev.value },
      "路由器验证通过，已保存",
    )
  )
    close();
}
function close() {
  secret.value = "";
  edit.value = undefined;
}
async function remove() {
  if (
    await s.act("delete", { kind: "router", id: del.value!.id }, "路由器已移除")
  )
    del.value = undefined;
}
const caps = (r: Report) =>
  [
    r.download ? "下载" : "",
    r.upload ? "上传" : "",
    r.ipv6 ? "IPv6" : "",
    r.clash ? "OpenClash 正在运行" : "",
  ].filter(Boolean);
async function keyFile(e: Event) {
  const input = e.target as HTMLInputElement;
  const file = input.files?.[0];
  secret.value = "";
  if (!file) return;
  if (file.size >= 32768) {
    input.value = "";
    return s.toast("请选择小于 32 KB 的密钥文件", true);
  }
  try {
    const key = await file.text();
    if (
      input.isConnected &&
      input.files?.[0] === file &&
      edit.value?.auth === "key"
    )
      secret.value = key;
  } catch {
    s.toast("无法读取私钥文件", true);
  }
}
</script>
<template>
  <div class="sectionhead">
    <div>
      <h2>路由器连接</h2>
      <p class="help">通过局域网 SSH 管理，不需要在路由器上安装服务。</p>
    </div>
    <Button @click="start()"><Plus />添加路由器</Button>
  </div>
  <Card v-if="!data.routers.length" class="panel empty">
    <RouterIcon />
    <h2>接入 OpenWrt</h2>
    <p>准备管理地址、SSH 凭据和实际连接终端的 LAN 接口。</p>
    <Button variant="outline" @click="s.act('demo', {}, '已添加模拟终端')"
      >先体验模拟设备</Button
    >
  </Card>
  <div class="cards">
    <Card class="panel stack" v-for="r in data.routers" :key="r.id">
      <div class="line">
        <div class="devicon"><RouterIcon /></div>
        <div class="grow">
          <h3>{{ r.name }}</h3>
          <small>{{
            r.kind === "mock" ? "仅模拟" : r.user + "@" + r.host + ":" + r.port
          }}</small>
        </div>
        <span class="dotlabel" :class="{ warn: s.status(r.id)?.error }">{{
          s.status(r.id)?.error
            ? "连接异常"
            : s.status(r.id)?.checked
              ? "连接正常"
              : "检测中"
        }}</span>
      </div>
      <Notice v-if="s.status(r.id)?.error">
        {{ s.status(r.id)?.error }}
      </Notice>
      <RouterInterfaces
        v-if="r.kind !== 'mock'"
        :router="r"
        :report="s.status(r.id)?.report"
      >
        <Button
          variant="outline"
          size="sm"
          class="ml-auto"
          @click="configureLan(r)"
          >配置接口</Button
        >
      </RouterInterfaces>
      <template v-if="s.status(r.id)?.report.version"
        ><div class="softbox">
          <b>{{ s.status(r.id)?.report.version }}</b>
          <p v-if="r.kind !== 'mock'" class="help">
            {{ s.status(r.id)?.report.lan }} ·
            {{ s.status(r.id)?.report.nets.join(" · ") }}
          </p>
          <div class="line flex-wrap">
            <Badge
              variant="secondary"
              class="pill accent"
              v-for="v in caps(s.status(r.id)!.report)"
              :key="v"
              >{{ v }}</Badge
            >
          </div>
        </div></template
      >
      <Notice v-if="s.status(r.id)?.report.missing.length">
        能力受限 · {{ s.status(r.id)?.report.missing.join("、") }}
      </Notice>
      <p class="help">
        发现 {{ s.status(r.id)?.report.clients.length || 0 }} 台终端 ·
        {{
          s.status(r.id)?.checked
            ? "最近检测 " + minute(s.status(r.id)!.checked)
            : "等待检测"
        }}
      </p>
      <div class="line">
        <Button
          variant="outline"
          :disabled="s.busy"
          size="sm"
          @click="s.act('refresh', { id: r.id }, '正在重新检查连接')"
          ><RefreshCw />重新检测</Button
        >
        <div class="grow" />
        <Button
          v-if="r.kind !== 'mock'"
          variant="ghost"
          size="sm"
          @click="start(r)"
          ><Pencil />编辑</Button
        ><IconAction label="移除路由器" @click="del = r"><Trash2 /></IconAction>
      </div>
    </Card>
  </div>
  <Modal
    v-if="lan"
    title="配置 LAN 限速接口"
    :description="lan.name + ' · 当前接口 ' + s.router(lan.id)?.interface"
    @close="lan = undefined"
  >
    <form class="stack" @submit.prevent="saveLan">
      <p class="help">
        选择终端接入的 LAN 口。切换后保留这条连接的
        {{ bound.length }} 台终端及其规则，无需重新输入 SSH 凭据。
      </p>
      <ChoiceGroup
        v-if="portOptions.length"
        title="检测到的 LAN 接口"
        :options="portOptions"
        v-model="lan.interface"
      />
      <Field class="field">
        <FieldLabel for="lan-interface">LAN 实际接口</FieldLabel>
        <Input
          id="lan-interface"
          v-model.trim="lan.interface"
          maxlength="15"
          required
          autocomplete="off"
        />
      </Field>
      <Notice v-if="isUplink(currentReport, lan.interface)"
        >{{ lan.interface }} 是外网出口，请选择 LAN 接口。</Notice
      >
      <Notice v-else-if="conflicting.length"
        >检测到 {{ conflicting[0].data.name }} 接在
        {{ s.port(conflicting[0].data) }}，选择
        {{
          lan.interface
        }}
        可能无法限制该终端。不同端口可以分别添加连接。</Notice
      >
      <DialogFooter class="actions flex-row">
        <Button
          type="button"
          variant="ghost"
          :disabled="s.busy"
          @click="lan = undefined"
          >取消</Button
        >
        <Button
          type="submit"
          :disabled="
            s.busy ||
            !lan.interface ||
            lan.interface === s.router(lan.id)?.interface ||
            isUplink(currentReport, lan.interface)
          "
        >
          <LoaderCircle v-if="s.busy" class="animate-spin" />{{
            s.busy ? "正在验证…" : "验证并切换"
          }}
        </Button>
      </DialogFooter>
    </form>
  </Modal>
  <Modal
    v-if="edit"
    :title="edit.id ? '编辑 OpenWrt' : '连接 OpenWrt'"
    @close="close"
  >
    <form class="stack" @submit.prevent="advance">
      <div class="line steps" role="list" aria-label="连接步骤">
        <span
          v-for="(l, i) in ['连接地址', '验证身份', '检查能力']"
          :key="l"
          role="listitem"
          :aria-current="step === i + 1 ? 'step' : undefined"
          :class="{ active: step === i + 1 }"
          >{{ i + 1 }}. {{ l }}</span
        >
      </div>
      <template v-if="step === 1">
        <Field class="field"
          ><FieldLabel for="router-name">路由器名称</FieldLabel
          ><Input id="router-name" required maxlength="48" v-model="edit.name"
        /></Field>
        <div class="cols">
          <Field class="field"
            ><FieldLabel for="router-host">局域网 IP 地址</FieldLabel
            ><Input id="router-host" v-model.trim="edit.host" required /></Field
          ><Field class="field"
            ><FieldLabel for="router-port">SSH 端口</FieldLabel
            ><Input
              id="router-port"
              type="number"
              min="1"
              max="65535"
              v-model.number="edit.port"
              required
          /></Field>
        </div>
        <p class="help">
          输入运行 Good Sleep 的主机可以访问的地址。下一步会先获取 SSH
          主机指纹。
        </p>
      </template>
      <template v-if="step === 2">
        <div class="softbox">
          <b>核实主机指纹后再发送凭据</b
          ><small class="mono break-all">{{ edit.fingerprint }}</small>
        </div>
        <div class="cols">
          <Field class="field"
            ><FieldLabel for="router-user">SSH 用户名</FieldLabel
            ><Input id="router-user" required v-model.trim="edit.user" /></Field
          ><Field class="field">
            <FieldLabel for="router-interface">LAN 实际接口</FieldLabel>
            <Input
              v-if="!interfaces.length"
              id="router-interface"
              required
              v-model.trim="edit.interface"
            />
            <Combobox
              v-else
              :model-value="edit.interface"
              :reset-search-term-on-blur="false"
              :reset-search-term-on-select="false"
              @update:model-value="
                (v) => {
                  if (edit && typeof v === 'string') edit.interface = v;
                }
              "
            >
              <ComboboxAnchor
                class="flex w-full items-center rounded-[9px] border border-input shadow-xs focus-within:ring-2 focus-within:ring-ring/40"
              >
                <ComboboxInput
                  v-model.trim="edit.interface"
                  id="router-interface"
                  required
                  autocomplete="off"
                />
                <ComboboxTrigger aria-label="选择已发现的接口" class="p-2"
                  ><ChevronDown class="size-4"
                /></ComboboxTrigger>
              </ComboboxAnchor>
              <ComboboxList class="w-(--reka-combobox-trigger-width)">
                <ComboboxViewport>
                  <ComboboxEmpty>使用输入的接口名称</ComboboxEmpty>
                  <ComboboxItem v-for="i in interfaces" :key="i" :value="i">{{
                    i
                  }}</ComboboxItem>
                </ComboboxViewport>
              </ComboboxList>
            </Combobox>
          </Field>
        </div>
        <ChoiceGroup
          title="认证方式"
          v-model="edit.auth"
          :options="[
            { value: 'key', name: 'SSH 私钥' },
            { value: 'password', name: 'SSH 密码' },
          ]"
          @update:model-value="secret = ''"
        />
        <template v-if="edit.auth === 'key'">
          <Field class="field">
            <FieldLabel for="ssh-file">未加密的 OpenSSH 私钥</FieldLabel>
            <Input id="ssh-file" type="file" @change="keyFile" />
          </Field>
          <Textarea
            rows="3"
            aria-label="粘贴 SSH 私钥"
            required
            v-model="secret"
            class="mono max-h-40"
            placeholder="也可在此粘贴私钥"
            spellcheck="false"
          />
        </template>
        <Field v-else class="field">
          <FieldLabel for="ssh-password">SSH 密码</FieldLabel>
          <Input
            id="ssh-password"
            type="password"
            autocomplete="off"
            required
            v-model="secret"
          />
        </Field>
        <p class="help">
          需要有管理流量队列的权限。凭据加密保存，编辑连接时需重新填写。
        </p>
      </template>
      <template v-if="step === 3 && report">
        <h3>{{ report.version }}</h3>
        <RouterInterfaces :router="edit" :report="report" />
        <p>发现 {{ report.clients.length }} 台设备 · {{ report.lan }}</p>
        <p class="help">
          可选物理接口 {{ report.interfaces.join("、") || "请手动核对" }}
        </p>
        <div class="line flex-wrap">
          <Badge
            variant="secondary"
            class="pill accent"
            v-for="v in caps(report)"
            :key="v"
            ><Check :size="14" />{{ v }}</Badge
          >
        </div>
        <Notice v-if="report.missing.length">
          缺少能力或冲突项 {{ report.missing.join("、") }}。请返回核对 LAN
          接口和固件配置。
        </Notice>
        <p class="help">
          能力检测仅检查环境。请确认
          {{ edit.interface }} 是终端流量经过的接口，硬件加速可能影响效果。
        </p>
      </template>
      <DialogFooter class="actions flex-row">
        <Button
          type="button"
          variant="outline"
          v-if="step > 1"
          :disabled="s.busy"
          @click="step--"
          >上一步</Button
        ><Button
          type="submit"
          :disabled="
            s.busy ||
            (step === 3 &&
              (!report?.download || isUplink(report, edit.interface)))
          "
          ><LoaderCircle class="animate-spin" v-if="s.busy" />{{
            s.busy
              ? "正在连接…"
              : ["获取指纹", "信任并测试连接", "验证并保存"][step - 1]
          }}<ArrowRight
        /></Button>
      </DialogFooter></form
  ></Modal>
  <ConfirmRemoval
    v-if="del"
    title="移除路由器"
    action="确认移除"
    @close="del = undefined"
    @confirm="remove"
    >确认移除「{{
      del.name
    }}」和保存的凭据？请先移除关联的终端。</ConfirmRemoval
  >
</template>
