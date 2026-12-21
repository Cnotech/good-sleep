import { toast as notify } from "vue-sonner";
import { defineStore } from "pinia";
import { ref, computed } from "vue";
export type Limit = { down: number | null; up: number | null };
export type Stage = Limit & { at: string };
export type Plan = { stages: Stage[]; end: string };
export type Rule = {
  id: string;
  name: string;
  description: string;
  enabled: boolean;
  anchor: "wake" | "start";
  work: Plan | null;
  off: Plan | null;
  same: boolean;
};
export type Day = {
  date: string;
  off: boolean;
  manual: boolean | null;
  default: boolean;
  missing: boolean;
  label: string;
};
export type Schedule = {
  day: Day;
  stages: (Limit & { time: number })[];
  end: number;
};
export type Entry = {
  day: Day;
  plans: { name: string; count?: number; window: Schedule }[];
};
export type Router = {
  id: string;
  name: string;
  kind: string;
  host: string;
  port: number;
  user: string;
  interface: string;
  fingerprint: string;
  auth: string;
};
export type Device = {
  id: string;
  name: string;
  mac: string;
  icon: string;
  router: string;
  rule: string | null;
};
export type Found = {
  mac: string;
  ip: string;
  ipv6: string;
  name: string;
  online: boolean;
};
export type Report = {
  version: string;
  lan: string;
  interfaces: string[];
  nets: string[];
  clash: boolean;
  missing: string[];
  download: boolean;
  upload: boolean;
  ipv6: boolean;
  clients: Found[];
};
export type Status = {
  checked: number;
  synced: number;
  error?: string;
  report: Report;
  applied: Record<string, Limit>;
};
export type Row = {
  data: Device;
  window: Schedule | null;
  desired: Limit | null;
  pass: number | null;
};
export type Log = {
  id: number;
  ts: number;
  kind: string;
  message: string;
  subject: string;
};
type Snapshot = {
  revision: number;
  devices: Row[];
  timelines: Record<string, Schedule[]>;
  routers: Router[];
  rules: Rule[];
  status: Record<string, Status>;
  today: Day;
  tomorrow: Day;
  years: number[];
  date: string;
  now: number;
  auto_update: boolean;
  error: string | null;
  updated: number | null;
};
export const copy = <T>(o: T): T => JSON.parse(JSON.stringify(o));
export const pad = (v: number) => String(v).padStart(2, "0");
export const cnTime = (ts: number) =>
  new Date((ts + 28800) * 1000).toISOString();
export const hm = (ts: number) => cnTime(ts).slice(11, 16);
export const minute = (ts: number) => cnTime(ts).slice(5, 16).replace("T", " ");
export const ymd = (d: Date) => d.toISOString().slice(0, 10);
export function dayLabel(s: string) {
  let d = new Date(s + "T00:00:00Z");
  return (
    d.getUTCMonth() +
    1 +
    "月" +
    d.getUTCDate() +
    "日 周" +
    "日一二三四五六"[d.getUTCDay()]
  );
}
export function rate(n?: number | null) {
  if (!n) return "不限";
  if (n >= 8000000 && n % 800000 === 0) return n / 8000000 + " MB/s";
  return n % 8000 === 0 ? n / 8000 + " KB/s" : n / 1000 + " Kbps";
}
export const remain = (s: number) =>
  pad(Math.floor(Math.max(s, 0) / 60)) + ":" + pad(Math.max(0, s) % 60);
export const useApp = defineStore("app", () => {
  const data = ref<Snapshot>(),
    initialized = ref(false),
    ready = ref(false),
    busy = ref(false),
    offline = ref(false),
    ts = ref(0),
    dialogOpen = ref(false),
    dialogError = ref("");
  let epoch = 0;
  function toast(msg: string, err = false) {
    if (err && dialogOpen.value) dialogError.value = msg;
    else if (err) notify.error(msg, { duration: 6500 });
    else notify.success(msg);
  }
  async function refresh() {
    const id = ++epoch;
    try {
      const r = await fetch("/api", { cache: "no-store" });
      if (!r.ok) throw Error();
      const d = await r.json();
      if (id != epoch) return;
      if (d.auth === false) {
        initialized.value = d.initialized;
        data.value = undefined;
      } else {
        data.value = d;
        ts.value = d.now;
      }
      offline.value = false;
      ready.value = true;
    } catch {
      offline.value = true;
    }
  }
  async function request<T = unknown>(
    op: string,
    payload: object = {},
  ): Promise<T> {
    const resp = await fetch("/api", {
      method: "POST",
      headers: { "Content-Type": "application/json", "X-Good-Sleep": "1" },
      body: JSON.stringify({ op, revision: data.value?.revision, ...payload }),
    });
    if (resp.status === 401) {
      await refresh();
      throw Error("登录已过期");
    }
    if (!resp.ok) {
      const msg = await resp.text();
      let error = "";
      try {
        error = JSON.parse(msg).error;
      } catch {}
      throw Error(error || "操作失败，请检查数据格式或网络");
    }
    return resp.json();
  }
  async function task(fn: () => Promise<unknown>, msg?: string) {
    if (busy.value) return false;
    dialogError.value = "";
    busy.value = true;
    try {
      await fn();
      if (msg) toast(msg);
      return true;
    } catch (e) {
      toast(e instanceof Error ? e.message : "网络异常", true);
      return false;
    } finally {
      busy.value = false;
    }
  }
  const act = (op: string, payload: object = {}, msg = "已保存") =>
    task(async () => {
      await request(op, payload);
      await refresh();
    }, msg);
  const status = (id: string) => data.value?.status[id];
  const rule = (id?: string | null) =>
    data.value?.rules.find((r) => r.id === id);
  const router = (id: string) => data.value?.routers.find((r) => r.id === id);
  function actual(row: Row) {
    return status(row.data.router)?.applied[row.data.mac];
  }
  function pending(row: Row) {
    const a = actual(row);
    return (
      !!a !== !!row.desired ||
      (a &&
        row.desired &&
        (a.down !== row.desired.down || a.up !== row.desired.up))
    );
  }
  const faults = computed(
    () => Object.values(data.value?.status || {}).filter((r) => r.error).length,
  );
  return {
    data,
    initialized,
    ready,
    busy,
    offline,
    ts,
    dialogError,
    dialogOpen,
    toast,
    refresh,
    request,
    task,
    act,
    status,
    rule,
    router,
    actual,
    pending,
    faults,
  };
});
