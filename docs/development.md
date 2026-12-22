# 开发与验证

## 代码入口

| 路径 | 职责 |
| --- | --- |
| `src/model.rs` | 北京时间、年度日历、跨午夜计划、时间窗口和有效速率 |
| `src/scheduler.rs` | 每台路由器的完整目标集合、串行下发、退避重试和年度同步 |
| `src/adapters/mod.rs` | 编译期接入器注册、能力报告、模拟设备 |
| `src/adapters/openwrt.rs` | russh 连接、主机指纹、SSH 登录、输入检查、命令生成及回执 |
| `src/adapters/probe.sh`、`apply.sh` | 编译进 Rust 程序，经 SSH 标准输入送给 sh，仅保存临时租约状态 |
| `src/api.rs`、`store.rs` | 管理接口、会话、SQLite 配置、日志和备份 |
| `web/src` | Vue 3、Pinia、Vue Router、shadcn-vue、Tailwind CSS 和 SVG 时间轴 |

浏览器每 5 秒读取快照。调度器与浏览器独立运行，每秒检查目标，配置变更会唤醒调度器。每个路由器同一时刻最多有一个后台同步任务，错误后以 2 至 30 秒的间隔重试。状态不跨进程复用，重启后按当前时间计算目标。概览时间轴按北京时间每秒滚动，显示过去 8 小时和未来 16 小时。后端按规则返回相邻日期的计划，覆盖跨日开始与起床两种归属。图例展示正在执行或未来 32 天内下一份计划。日期预览和实际执行使用相同的窗口计算。概览、阶段编辑和七天预览共用线性速率轴，从零到顶部等分为五段。不限速仍用 null 表示，顶部只标记「不限速」。绘图时默认按 80,000,000 bit/s（10 MB/s）计算满高，实际限速达到该值时自动上调，所有阶段始终按相同的线性比例绘制。七天图每列为 24 小时，列边界按七天中相对归属日最早开始和最晚结束的中点对齐。这样起床日规则的前一晚也在对应列内，悬停可查看实际日期与时间。

## 接入器扩展

在 `src/adapters` 新增编译期模块并在 `resolve` 注册。`Adapter::inspect` 的 `target` 为 `None` 时只探测。`Some((targets, ttl))` 表示该连接上的完整期望状态，空集合要求撤销所有本实例限速。每个 MAC 按上下行分别传递可选的 bit/s 上限。接入器负责把身份映射到路由器可用的设备标识、检查能力、执行并确认结果，失败返回错误供调度器重试。不要把管理密钥或认证响应写进报告或日志。

将来接入华为家庭路由器时可复用调度器、规则和设备绑定。需要根据真机型号实现局域网会话、认证、终端 ID 映射、速率精度、读回及断联策略。当前管理接口的新建流程和前端向导仅开放 OpenWrt，届时需增加对应的配置校验和向导。没有加载外部脚本或动态库的插件入口。

## 接口

同源 `GET /api` 返回初始化状态，登录后返回规则、终端、能力报告、计划和最近的成功回执。`POST /api` 发送 JSON，需提供 `X-Good-Sleep: 1`。登录会话通过 HttpOnly Cookie 传递，12 小时过期。管理界面提交编辑时携带打开表单时的 `revision`。发生并发写入冲突请重新打开表单。失败通常返回 `{"error":"原因"}`。

| op | 关键字段 |
| --- | --- |
| setup / login / password / logout | password，改密还需 new |
| fingerprint / inspect / router | router 对象，后两步需 secret |
| router_interface | 已保存的 OpenWrt 连接 id、新的 LAN 接口名 interface、revision。沿用原地址、指纹和凭据，先检测再切换 |
| refresh | 路由器 id |
| device | device 对象，rule 为单一 ID 或 null |
| rule | rule 对象，可选 devices 为选中终端 ID 的完整列表 |
| delete | kind 为 router、device 或 rule，另传 id |
| pass | 终端 id 和 minutes，限 30 或 60 |
| test_start | 终端 id 和 limit（down、up 以 bit/s 计，留空用 null），返回本次测试的 token |
| test_renew / test_stop | 终端 id 和本次测试的 token。弹窗每 15 秒续期，60 秒未续期自动结束 |
| calendar / preview | date 为起始日期，分别返回 42 天与 7 天，预览还需 rule |
| override / year / update | 单日使用 date 和 off，null 清除修正。导入用 year 对象。联网更新无参数 |
| settings / logs | auto_update 开关，或可选的日志分页游标 before |
| export / restore | 备份口令 password，恢复还需 file 字符串 |
| demo | 创建一套本机模拟数据 |

具体字段结构见 `web/src/store.ts` 和 `src/model.rs`。规则示例使用十进制 bit/s。

```json
{
  "op": "rule",
  "rule": {
    "id": "",
    "name": "日常作息",
    "enabled": true,
    "anchor": "wake",
    "same": true,
    "work": {
      "stages": [
        {"at": "00:00", "down": 1600000, "up": null},
        {"at": "01:00", "down": 160000, "up": null}
      ],
      "end": "09:00"
    },
    "off": null
  }
}
```

## 验证

在项目根目录执行。浏览器测试启动两个顺序运行的临时实例，使用本机 18732 和 18733 端口。可用 `GS_CHROMIUM` 指定已有 Chromium 可执行文件，跳过安装步骤。

```sh
cd web
corepack enable pnpm
pnpm install --frozen-lockfile
pnpm run build
cd ..
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
cd web
pnpm exec playwright install chromium
pnpm test
```

开发时启动 `cargo run`，另开终端在 `web` 目录运行 `pnpm run dev`，Vite 将 API 代理到 127.0.0.1 的 8732 端口。单独执行 cargo 构建而没有 web/dist 时，仅后端可用。

### 可选 UTM 联调

仅在[专用实验环境](openwrt.md)运行。不要同时运行其他控制该实验端口的实例。下面的 Rust 用例会在 eth0 临时创建、修改并释放两台实验终端的队列，测试停止续期后的自动清理。浏览器用例设置这两个变量后，还会验证 OpenWrt 连接向导和 OpenClash 检测。实验 SSH 首条记录须对应此路由器。

```sh
export GS_TEST_KEY="$HOME/GoodSleep-Lab/id_ed25519"
export GS_TEST_FINGERPRINT="$(ssh-keygen -lf "$HOME/GoodSleep-Lab/known_hosts" | awk 'NR==1 {print $2}')"
cargo test --locked live_openwrt -- --ignored --nocapture
cd web
pnpm test
```
