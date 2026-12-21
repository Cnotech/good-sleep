import { test, expect } from "@playwright/test";
import { spawn } from "node:child_process";
import { tmpdir } from "node:os";
import { mkdtemp, rm } from "node:fs/promises";
import { join } from "node:path";
import { once } from "node:events";
import { randomBytes } from "node:crypto";
import type { Row } from "../src/store";

test("初始化、规则、设备、放行、日历、加密迁移和移动界面", async ({
  page,
}, testInfo) => {
  const password = randomBytes(16).toString("hex");
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  const tmp = await mkdtemp(join(tmpdir(), "good-sleep-test-"));
  const start = async (port: number) => {
    const url = "http://127.0.0.1:" + port;
    const child = spawn("../target/debug/good-sleep", [], {
      env: {
        ...process.env,
        GS_BIND: "127.0.0.1:" + port,
        GS_DATA: join(tmp, String(port)),
      },
      stdio: ["ignore", "pipe", "inherit"],
    });
    await once(child.stdout, "data");
    await page.goto(url);
    return child;
  };
  const btn = (name: string) => page.getByRole("button", { name, exact: true });
  const nav = (name: string) =>
    page.getByRole("navigation").getByText(name).click();
  const capture = async (name: string) =>
    page.screenshot({
      path: testInfo.outputPath(name + ".png"),
      fullPage: true,
      animations: "disabled",
    });
  const init = async () => {
    await page.getByLabel("管理密码").fill(password);
    await page.getByLabel("确认密码").fill(password);
    await btn("创建并进入").click();
    await expect(btn("体验模拟设备")).toBeVisible();
  };
  const size = async (width: number) => {
    await page.setViewportSize({ width, height: 880 });
    await expect
      .poll(() => page.evaluate(() => document.documentElement.scrollWidth))
      .toBeLessThanOrEqual(width);
  };
  let server = await start(18732);
  try {
    await init();
    if (process.env.GS_TEST_KEY && process.env.GS_TEST_FINGERPRINT) {
      await nav("路由器");
      await btn("添加路由器").click();
      const wizard = page.getByRole("dialog");
      await wizard.getByLabel("局域网 IP 地址").fill("127.0.0.1");
      await wizard.getByLabel("SSH 端口").fill("22822");
      await btn("获取指纹").click();
      await expect(wizard.locator(".mono").first()).toHaveText(
        process.env.GS_TEST_FINGERPRINT,
        { timeout: 20000 },
      );
      await wizard
        .locator("input[type=file]")
        .setInputFiles(process.env.GS_TEST_KEY);
      await btn("信任并测试连接").click();
      await expect(wizard.getByText("OpenClash 正在运行")).toBeVisible({
        timeout: 30000,
      });
      await btn("验证并保存").click();
      await expect(wizard).toHaveCount(0, { timeout: 30000 });
      await expect(page.getByText("连接正常")).toBeVisible({ timeout: 20000 });
      await btn("移除路由器").click();
      await btn("确认移除").click();
      await expect(page.getByText("先体验模拟设备")).toBeVisible();
      await nav("概览");
    }
    await btn("体验模拟设备").click();
    await expect(page.locator(".timeline")).toHaveCount(3);
    await expect(page.locator("[data-sonner-toast]")).toHaveCount(0, {
      timeout: 6500,
    });
    await expect(page.locator(".plotgrid.live .now")).toHaveCount(3);
    const defaultTicks = [
      "不限速",
      "8 MB/s",
      "6 MB/s",
      "4 MB/s",
      "2 MB/s",
      "0",
    ];
    await expect(
      page.locator(".timeline .y-axis").first().locator("span"),
    ).toHaveText(defaultTicks);
    await capture("overview");
    await size(390);
    await expect(page.locator("aside")).toBeHidden();
    await capture("mobile");
    await btn("切换主题").click();
    await btn("展开导航").click();
    await nav("限速规则");
    const minis = page.locator(".mini-plot");
    await expect(minis).toHaveCount(2);
    await expect(minis.locator(".y-axis, .legend, .tick")).toHaveCount(0);
    await expect(minis.first().locator(".point")).toHaveCount(2);
    await minis.first().locator(".plotgrid").hover();
    await expect(minis.first().locator(".tip")).toContainText("20 KB/s");
    await capture("mobile-rule-summary");
    await btn("删除规则").first().click();
    await btn("确认删除").click();
    await expect(
      page.getByRole("alertdialog").getByRole("alert"),
    ).toContainText("解除规则关联");
    await btn("取消").click();
    await btn("新建规则").click();
    await expect(page.getByRole("dialog").getByRole("alert")).toHaveCount(0);
    await page.getByPlaceholder("例如 日常作息").fill("测试计划");
    const dialog = page.getByRole("dialog");
    await expect
      .poll(() => dialog.evaluate((e) => e.scrollWidth - e.clientWidth))
      .toBeLessThanOrEqual(1);
    await expect(dialog.locator(".now")).toHaveCount(0);
    const radio = (name: string) =>
      dialog.getByRole("radio", { name, exact: true });
    await expect(radio("起床日")).toBeChecked();
    await radio("起床日").focus();
    await page.keyboard.press("ArrowRight");
    await expect(radio("开始日")).toBeChecked();
    await dialog.getByText("起床日", { exact: false }).first().click();
    await expect(radio("起床日")).toBeChecked();
    await expect(btn("保存规则")).toBeInViewport();
    await capture("mobile-rule");
    const clock = (label: string) =>
      page.getByRole("button", { name: new RegExp("^" + label + " ") });
    const picker = (label: string) =>
      page.getByRole("dialog", { name: new RegExp("^" + label + "( |$)") });
    const setClock = async (label: string, value: string) => {
      await clock(label).click();
      const box = picker(label);
      const [hour, minute] = value.split(":");
      await box.getByRole("textbox", { name: "小时" }).fill(hour);
      await box.getByRole("textbox", { name: "分钟" }).fill(minute);
      await box.getByRole("button", { name: "确定" }).click();
      await expect(clock(label)).toContainText(value);
    };
    const hourLabel = "第1阶段时间";
    await clock(hourLabel).click();
    const box = picker(hourLabel);
    const choice = (name: string, digits: string) =>
      box
        .getByRole("radiogroup", { name })
        .getByRole("radio", { name: digits, exact: true });
    await choice("小时", "23").click();
    await choice("分钟", "57").click();
    await expect(choice("分钟", "57")).toBeChecked();
    await capture("time-picker");
    await box.getByRole("button", { name: "确定" }).click();
    await expect(clock(hourLabel)).toContainText("23:57");
    await expect(dialog.locator(".stage").getByText("次日")).toBeVisible();
    await clock(hourLabel).click();
    await box.getByRole("textbox", { name: "小时" }).fill("24");
    await expect(box.getByRole("button", { name: "确定" })).toBeDisabled();
    await page.keyboard.press("Escape");
    await expect(clock(hourLabel)).toContainText("23:57");
    const week = page.locator(".weekly");
    const days = week.getByRole("tab");
    const switchPlan = (name: string) =>
      dialog.getByRole("tab", { name, exact: true }).click();
    await switchPlan("节假日");
    await dialog.getByLabel("沿用工作日计划").check();
    await btn("预览七天").click();
    await expect(week.locator(".legend")).toContainText("前日 23:57");
    await radio("开始日").click();
    await expect(week).toHaveCount(0);
    await btn("预览七天").click();
    await expect(week.locator(".legend")).toContainText("次日 09:00");
    await radio("起床日").click();
    await dialog.getByLabel("沿用工作日计划").uncheck();
    await switchPlan("工作日");
    await setClock(hourLabel, "00:00");
    const checkRatio = async (plot: typeof dialog) => {
      await expect(plot.locator(".y-axis span")).toHaveText(defaultTicks);
      const heights = await plot.evaluate((el) => {
        const center = (e: Element) => {
          const rect = e.getBoundingClientRect();
          return rect.top + rect.height / 2;
        };
        const base = center(el.querySelector(".y-axis span:last-child")!);
        const full =
          base - center(el.querySelector(".y-axis span:first-child")!);
        return Array.from(
          el.querySelectorAll(".point"),
          (p) => (base - center(p)) / full,
        );
      });
      expect(heights[0]).toBeCloseTo(0.02, 3);
      expect(heights[1]).toBeCloseTo(0.002, 3);
    };
    await checkRatio(dialog.locator(".plot"));
    await btn("预览七天").click();
    await expect(days).toHaveCount(7);
    await days.last().click();
    await expect(days.last()).toHaveAttribute("aria-selected", "true");
    await expect(week.locator(".y-axis span")).toHaveText(defaultTicks);
    await expect(week.locator("g path[stroke]").first()).toHaveAttribute(
      "d",
      /V92[.]32 .*V93[.]832/,
    );
    await capture("mobile-week");
    await size(320);
    await expect
      .poll(() => dialog.evaluate((e) => e.scrollWidth - e.clientWidth))
      .toBeLessThanOrEqual(1);
    expect(
      await days.evaluateAll((nodes) =>
        nodes.every((n) => n.scrollWidth <= n.clientWidth + 1),
      ),
    ).toBe(true);
    await capture("small-rule");
    await size(1360);
    await expect(dialog).toBeVisible();
    await expect
      .poll(() => dialog.evaluate((e) => e.clientWidth))
      .toBeLessThanOrEqual(768);
    await capture("week");
    await week.locator(".plotgrid").click();
    await expect(days.nth(3)).toHaveAttribute("aria-selected", "true");
    await radio("开始日").click();
    await radio("起床日").click();
    await dialog
      .getByRole("tab", { name: "工作日", exact: true })
      .scrollIntoViewIfNeeded();
    await dialog.evaluate((el) => (el.scrollTop = 0));
    await capture("rule");
    const unit = dialog.getByRole("combobox", { name: "第1阶段下载单位" });
    await unit.click();
    await page.getByRole("option", { name: "Mbps", exact: true }).click();
    await expect(dialog.getByLabel("第1阶段下载速度")).toHaveValue("1.6");
    await unit.click();
    await page.getByRole("option", { name: "KB/s", exact: true }).click();
    await expect(dialog.getByLabel("第1阶段下载速度")).toHaveValue("200");
    await btn("添加阶段").click();
    await expect(dialog.getByRole("button", { name: /阶段时间/ })).toHaveCount(
      3,
    );
    await btn("删除阶段").last().click();
    const speed = dialog.getByLabel("第1阶段下载速度");
    await speed.fill("5000");
    await expect(dialog.locator(".y-axis span")).toHaveText(defaultTicks);
    await expect
      .poll(() =>
        dialog
          .locator(".point")
          .first()
          .evaluate((el) => parseFloat((el as HTMLElement).style.top)),
      )
      .toBeCloseTo(52);
    await speed.fill("12000");
    await expect(dialog.locator(".y-axis span")).toHaveText([
      "不限速",
      "12 MB/s",
      "9 MB/s",
      "6 MB/s",
      "3 MB/s",
      "0",
    ]);
    await speed.fill("2000");
    await expect(dialog.locator(".y-axis")).toContainText("2 MB/s");
    await dialog.getByLabel("第1阶段下载速度").fill("200");
    const now = Date.now() + 28800000;
    const time = (m: number) =>
      new Date(now + m * 60000).toISOString().slice(11, 16);
    await setClock(hourLabel, time(-120));
    await setClock("第2阶段时间", time(-60));
    await setClock("解除时间", time(110));
    await dialog.getByLabel("第2阶段上传速度").fill("10");
    await dialog.getByRole("tab", { name: "节假日" }).click();
    await dialog.getByLabel("沿用工作日计划").check();
    await dialog.getByText("我的 iPhone").click();
    await btn("预览七天").click();
    await expect(days).toHaveCount(7);
    await expect(week.locator("g path[stroke]")).toHaveCount(2);
    await expect(week.locator(".legend")).toContainText("10 KB/s");
    await btn("保存规则").click();
    await expect(dialog).toHaveCount(0);
    await expect(minis).toHaveCount(4);
    const traces = minis.locator("g.future path[stroke]");
    await expect(traces).toHaveCount(6);
    expect(await traces.nth(2).getAttribute("d")).toEqual(
      await traces.nth(4).getAttribute("d"),
    );
    await capture("rule-summary");
    await nav("概览");
    await expect(btn("临时放行")).toBeVisible({ timeout: 11000 });
    const live = page
      .locator(".timeline")
      .filter({ hasText: "我的 iPhone" })
      .locator(".plotgrid");
    await expect(live.locator(".now small")).toHaveText(/^\d{2}:\d{2}$/);
    await expect(live.locator(".point.past")).toHaveCount(2);
    await checkRatio(live.locator("..").locator(".."));
    const marker = live.locator(".now");
    const position = () =>
      live
        .locator(".point.past")
        .first()
        .evaluate((el) => parseFloat(el.style.left));
    const before = await position();
    await expect.poll(position).toBeLessThan(before);
    expect(
      await marker.evaluate((el) => parseFloat(el.style.left)),
    ).toBeCloseTo(100 / 3);
    const strokes = await live
      .locator("g path[stroke]")
      .evaluateAll((nodes) => nodes.map((n) => getComputedStyle(n).stroke));
    expect(strokes[0]).toBe(strokes[1]);
    expect(strokes[0]).not.toBe(strokes[2]);
    expect(strokes[2]).not.toBe(strokes[3]);
    await capture("active");
    await btn("临时放行").click();
    await btn("30 分钟").click();
    await expect(page.locator(".timeline").getByText("临时放行")).toBeVisible({
      timeout: 10000,
    });
    await nav("作息日历");
    await page.getByRole("radio", { name: "节假日" }).click();
    await expect(page.getByRole("radio", { name: "节假日" })).toBeChecked();
    await expect(page.getByText(/已手动修正/)).toBeVisible();
    await capture("calendar");
    await page.getByRole("radio", { name: "跟随日历" }).click();
    await expect(page.getByText(/已手动修正/)).toHaveCount(0);
    await nav("终端设备");
    await btn("添加终端").click();
    await dialog.getByText("客厅电视", { exact: false }).click();
    await btn("保存终端").click();
    const tv = page.locator(".device").filter({ hasText: "客厅电视" });
    const testLimit = tv.getByRole("button", { name: "测试", exact: true });
    const applied = async () => {
      const snapshot = await (
        await page.request.get(new URL("/api", page.url()).href)
      ).json();
      const { data } = snapshot.devices.find(
        (r: Row) => r.data.name === "客厅电视",
      );
      return snapshot.status[data.router].applied[data.mac] ?? null;
    };
    await size(390);
    await testLimit.click();
    await expect(dialog).toContainText("未绑定规则");
    await capture("limit-test");
    await btn("开始测试").click();
    await expect(dialog.getByText("测试规则已下发")).toBeVisible();
    expect(await applied()).toEqual({ down: 1600000, up: null });
    await btn("关闭").click();
    await expect.poll(applied).toBeNull();
    await size(1360);
    await tv.getByRole("button", { name: "编辑" }).click();
    await dialog.getByRole("combobox", { name: "关联规则" }).click();
    await page.getByRole("option", { name: "测试计划" }).click();
    await expect(
      dialog.getByRole("combobox", { name: "关联规则" }),
    ).toContainText("测试计划");
    await capture("device");
    await btn("保存终端").click();
    await expect(page.locator(".device")).toHaveCount(4);
    await expect.poll(applied).not.toBeNull();
    const original = await applied();
    await testLimit.click();
    await dialog.getByLabel("下载速度").fill("");
    await expect(btn("开始测试")).toBeDisabled();
    await dialog.getByLabel("下载速度").fill("67");
    await dialog.getByLabel("上传速度").fill("35");
    await btn("开始测试").click();
    await expect(dialog.getByText("测试规则已下发")).toBeVisible();
    expect(await applied()).toEqual({ down: 536000, up: 280000 });
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
    await expect.poll(applied).toEqual(original);
    await testLimit.click();
    await btn("开始测试").click();
    await expect(dialog.getByText("测试规则已下发")).toBeVisible();
    await btn("结束测试并恢复").click();
    await expect.poll(applied).toEqual(original);
    await testLimit.click();
    await btn("开始测试").click();
    await expect(dialog.getByText("测试规则已下发")).toBeVisible();
    await page.reload();
    await expect.poll(applied).toEqual(original);
    await expect(testLimit).toBeEnabled();
    await btn("移除终端").last().click();
    await expect(page.getByRole("alertdialog")).toBeVisible();
    await btn("取消").click();
    await expect(page.locator(".device")).toHaveCount(4);
    await nav("路由器");
    await expect(page.getByText("模拟路由器")).toBeVisible();
    // Show a saved multi-port OpenWrt connection without contacting a router.
    let lan = "eth0";
    await page.route("**/api", async (route) => {
      const req = route.request();
      if (req.method() === "GET") {
        const response = await route.fetch();
        const state = await response.json();
        const r = state.routers[0];
        Object.assign(r, {
          kind: "openwrt",
          name: "OpenWrt",
          host: "192.168.5.1",
          port: 22,
          user: "root",
          interface: lan,
        });
        Object.assign(state.status[r.id].report, {
          version: "OpenWrt",
          interfaces: ["eth0", "eth2", "eth3"],
          ports: { [state.devices[0].data.mac]: "eth2" },
          wan4: [{ device: "eth1", logical: "wan", physical: "eth1" }],
          wan6: [{ device: "eth1", logical: "wan6", physical: "eth1" }],
        });
        await route.fulfill({ json: state });
      } else if (req.postDataJSON().op === "router_interface") {
        const payload = req.postDataJSON();
        expect(Object.keys(payload).sort()).toEqual([
          "id",
          "interface",
          "op",
          "revision",
        ]);
        lan = payload.interface;
        await route.fulfill({ json: {} });
      } else await route.continue();
    });
    await page.reload();
    await expect(page.getByText("eth1", { exact: true })).toHaveCount(2);
    await capture("router-ports");
    await btn("配置接口").click();
    await expect(btn("验证并切换")).toBeDisabled();
    await dialog.getByLabel("LAN 实际接口").fill("eth1");
    await expect(dialog.getByRole("alert")).toContainText("外网出口");
    await expect(btn("验证并切换")).toBeDisabled();
    await dialog.getByRole("radio", { name: "eth2" }).click();
    await expect(dialog.getByLabel("LAN 实际接口")).toHaveValue("eth2");
    await size(390);
    await capture("switch-port");
    await btn("验证并切换").click();
    await expect(dialog).toHaveCount(0);
    await expect(page.getByText("eth2", { exact: true })).toBeVisible();
    await page.unroute("**/api");
    await size(1360);
    await page.reload();
    await expect(page.getByText("模拟路由器")).toBeVisible();
    await btn("添加路由器").click();
    await dialog.getByLabel("局域网 IP 地址").fill("0.0.0.0");
    await dialog.getByLabel("SSH 端口").fill("22822");
    await btn("获取指纹").click();
    await expect(dialog.getByRole("alert")).toContainText("局域网或回环地址");
    await page.keyboard.press("Escape");
    // Exercise authentication controls with a local stub, never a live password.
    await page.route("**/api", async (route) => {
      const req = route.request();
      if (req.method() === "POST" && req.postDataJSON().op === "fingerprint") {
        await route.fulfill({ json: { fingerprint: "SHA256:demo" } });
      } else if (
        req.method() === "POST" &&
        req.postDataJSON().op === "inspect"
      ) {
        await route.fulfill({
          json: {
            report: {
              version: "测试设备",
              interfaces: ["eth0", "eth1"],
              lan: "br-lan",
              missing: [],
              download: true,
              upload: true,
              ipv6: true,
              nets: [],
              clients: [],
            },
          },
        });
      } else await route.continue();
    });
    await btn("添加路由器").click();
    await btn("获取指纹").click();
    await expect(dialog.getByRole("radio", { name: "SSH 私钥" })).toBeChecked();
    await dialog.locator("input[type=file]").setInputFiles({
      name: "test-key",
      mimeType: "text/plain",
      buffer: Buffer.from("demo-key"),
    });
    await expect(dialog.locator("textarea")).toHaveValue("demo-key");
    await dialog.getByRole("radio", { name: "SSH 密码" }).click();
    await expect(dialog.locator("input[type=password]")).toHaveValue("");
    await dialog.locator("input[type=password]").fill("example-only");
    await dialog.getByRole("radio", { name: "SSH 私钥" }).click();
    await expect(dialog.locator("textarea")).toHaveValue("");
    await capture("auth");
    await dialog.locator("textarea").fill("demo-key");
    await btn("信任并测试连接").click();
    await btn("上一步").click();
    await btn("选择已发现的接口").click();
    await page.getByRole("option", { name: "eth1" }).click();
    await expect(dialog.getByLabel("LAN 实际接口")).toHaveValue("eth1");
    await dialog.getByLabel("LAN 实际接口").fill("br-lan");
    await dialog.locator("textarea").click();
    await expect(dialog.getByLabel("LAN 实际接口")).toHaveValue("br-lan");
    await page.keyboard.press("Escape");
    await page.unroute("**/api");
    await nav("执行记录");
    await expect(page.locator(".event")).not.toHaveCount(0);
    await page.getByRole("combobox", { name: "筛选记录" }).click();
    await page.getByRole("option", { name: "操作", exact: true }).click();
    await expect(page.locator(".event .pill").first()).toHaveText("操作");
    await nav("系统设置");
    await btn("修改密码").click();
    await dialog.locator("input").first().fill(password);
    const replacement = randomBytes(16).toString("hex");
    await dialog.locator("input").nth(1).fill(replacement);
    await dialog.locator("input").last().fill(replacement);
    await btn("确认修改密码").click();
    await expect(dialog).toHaveCount(0);
    await btn("退出登录").click();
    await page.getByLabel("管理密码").fill(replacement);
    await btn("登录").click();
    await btn("导出备份").click();
    await dialog.locator("input").first().fill(password);
    await dialog.locator("input").last().fill(password);
    const dl = page.waitForEvent("download");
    await btn("确认导出备份").click();
    const save = join(tmp, "copy.gs");
    await (await dl).saveAs(save);
    await btn("退出登录").click();
    await expect(btn("登录")).toBeVisible();
    server.kill();
    await once(server, "exit");
    server = await start(18733);
    await init();
    await nav("系统设置");
    await btn("恢复备份").click();
    await dialog.locator("input[type=file]").setInputFiles(save);
    await dialog.locator("input[type=password]").fill(password);
    await btn("确认恢复备份").click();
    await expect(dialog).toHaveCount(0);
    await nav("概览");
    await expect(page.locator(".timeline")).toHaveCount(4);
    await expect(btn("临时放行")).toHaveCount(2, { timeout: 11000 });
    await btn("临时放行").first().click();
    await btn("1 小时").click();
    await expect(page.locator(".statusrow").getByText(/剩余/)).toHaveCount(1);
    await nav("终端设备");
    await btn("移除终端").last().click();
    await btn("确认移除").click();
    await expect(page.getByRole("alertdialog")).toHaveCount(0);
    await expect(page.locator(".device")).toHaveCount(3);
    await test.step("轮询返回上一秒的时间时，概览时钟仍连续走秒", async () => {
      await nav("概览");
      const start = Date.parse("2026-12-21T22:03:54.500+08:00");
      await page.clock.install({ time: start - 10000 });
      await page.clock.pauseAt(new Date(start));
      let poll = 0;
      await page.route("**/api", async (route) => {
        const i = poll++;
        await route.fulfill({
          json: {
            now: Math.floor(start / 1000) + i * 5 - (i === 1 ? 1 : 0),
            date: "2026-12-21",
            today: {},
            tomorrow: { off: i === 1 },
            status: {},
            devices: [],
            routers: [],
          },
        });
      });
      await page.reload();
      const clock = page.locator(".bigtime");
      await expect(clock).toHaveText("22:03:54");
      await page.clock.runFor(5000);
      await expect(page.locator(".greeting")).toContainText("明天是节假日");
      await expect(clock).toHaveText("22:03:59");
      await page.clock.runFor(500);
      await expect(clock).toHaveText("22:04:00");
      await page.clock.runFor(4500);
      await expect(page.locator(".greeting")).toContainText("明天是工作日");
      await expect(clock).toHaveText("22:04:04");
    });
    expect(errors).toEqual([]);
  } finally {
    server.kill();
    await rm(tmp, { recursive: true, force: true });
  }
});
