# Micro Break 设计

## 目标

在 OpenIDEA 里做一个**纯后台**的休息提醒：到点弹一条带按钮的通知，提醒护眼、
颈肩和腰背活动；状态栏显示下次休息；一个设置页管理所有提醒项。

不做什么：

- 不做侧栏面板、仪表盘、统计图表。
- 不做账号、云同步、遥测。
- 不联网（零网络权限）。
- 不写医疗承诺，只做提醒。

## 默认值（有依据）

| 项目 | 间隔 | 单次 | 默认 | 依据 |
|---|---|---|---|---|
| 眼睛 | 20 分钟 | 20 秒，看 6 米外，多眨眼 | 开 | AOA 20-20-20；Mayo Clinic |
| 颈肩 | 30 分钟 | 30 秒，转头/侧屈各 15–30 秒 | 开 | Mayo/NHS 每 20–30 分钟改变姿势；Radwan 2022 |
| 腰背 | 30 分钟 | 2 分钟起身走动 | 开 | EU-OSHA；BMC 2024 主动休息 RCT |
| 长时间休息 | 120 分钟 | 10 分钟 | 关 | AOA 每 2 小时 15 分钟；EU-OSHA |
| 手腕 | 45 分钟 | 20 秒 | 关 | 常见 RSI 建议（无强证据，默认关） |

证据边界：颈肩"预防疼痛"的高质量证据确定性很低（Cochrane 2025），所以文案只写
"提醒活动"，不写"治疗/矫正"。

## 调度

状态（storage `microbreak.state.v1`）：

```json
{
  "next_due": {"eyes": 1765340000000, "neck": 1765340600000},
  "disabled_until": null,
  "paused": false
}
```

- 只给启用项排期；`next_due` 是 Unix 毫秒。
- 一个 `tick` 定时器：醒来后找最早到期的项；为了状态栏倒计时，最多 60 秒醒一次。
- 到点：收集所有 `next_due <= now + 1s` 的启用项，合并成一条通知；把每项
  `next_due = now + interval`；重新排期。
- 未确认提醒：发出通知时记 `unacked_since`；上一条还没被处理前，再到期的项只推进
  `next_due`，不再弹新通知，避免离开电脑后通知越堆越多。点通知按钮
  （`ack` / `take-break` / `snooze`）、回到编辑器（`editor-focused` / `file-opened` /
  `file-saved`）或修改设置后清除 `unacked_since`，恢复正常弹窗。`pending` 保留给
  延迟点击的「延后」按钮。
- `take-break`：用本次通知里最长的 `duration` 排 `break-end`，到点提示休息结束。
- `snooze`：优先用持久化的 `pending`（本次通知到期的项），把它们设为 `now + snoozeMinutes`；
  没有待处理的通知时（状态栏菜单直接点），把每个启用项从各自 `next_due` 后移。
  `pending` 会随状态一起持久化，实例被回收后点通知按钮仍然按“点击时间 + 延后”计算。
- `disable-today`：`disabled_until = now + 24h`，**保留一个到期 tick**，到点自动恢复。
- `pause-hour`：`disabled_until = now + 1h`，同样保留到期 tick，不依赖用户再点编辑器。
- `resume`：清掉暂停/`disabled_until`；恢复时把已过期项重置。
- `settings-changed`：重新读取设置、重排。
- 重启策略：
  - `smart`（默认）：未来到期保留；已过期重置为 `now + interval`；不补弹。
  - `reset`：每次启动全部重置。
- 工作时段：v0.1 不做（WASI 没有本地时区）；用暂停/恢复代替，后续再评估。

## 通知

标题：`该休息一下了` / `Time for a micro break`。

正文：只列本次到期的项，每行一条可执行动作；眼睛那条必须带 20-20-20 原文。

按钮只放**马上要做、且可逆**的选择，最后再放一个无害的关闭按钮：

- `开始休息` → `take-break`
- `延后 N 分钟` → `snooze`
- `知道了` → `ack`（空命令，只关闭弹窗）

`暂停 1 小时` / `今天不再提醒` / `恢复提醒` 不进弹窗，放在状态栏菜单里。弹窗按钮挨得近，
误点“不再提醒”会静音 24 小时，代价和弹窗的使用频率不匹配。点完「开始休息 / 延后」后
不再弹确认通知，状态栏直接反映新状态。

宿主会在按钮后面追加自己的「不再显示」链接，点了会把整个插件通知组关掉。插件 API
去不掉这个链接，所以把无害的「知道了」放在最后当缓冲：误点最多关掉当前弹窗。
恢复通知分组：IDE `Settings › Notifications` 里把 Plugins 的显示方式改回 Balloon
（气泡）；插件无权读写这个设置。

### 多窗口

- 整个 IDE 只保留**一个全局计时**，不为每个窗口单独计时，避免同一提醒弹多次。
- 插件订阅 `editor-focused` / `file-opened` / `project-closed`，记住最近聚焦窗口的
  `Project`；到点用 `Project::notify` 只发到那个项目窗口（同项目多窗口时宿主选最近聚焦的）。
- 还没有聚焦事件（刚启动）或项目已关闭时，回退到全局 `notify_with_actions`。
- 通知按钮在弹出它的窗口里执行；点击状态栏也会把该窗口记为最近聚焦。

## 状态栏

- id `microbreak`，清单里先声明，代码用 `set_status_item_menu` 更新文字和菜单。
- 显示 `休息 19分` / `Break 19m`；到期显示 `该休息了` / `Break now`；
  暂停显示 `已暂停` / `Paused`。tooltip 给出下次休息的相对时间。
- 点击**打开菜单**，不直接暂停：`开始休息` / `延后 N 分钟` / `暂停 1 小时` /
  `今天不再提醒`（未暂停时）或 `恢复提醒`（已暂停时）/ `设置`。
- 暂停类操作都在菜单里明确选择，单击状态栏不会误触无限期暂停。

## 设置页

`plugin/settings/general.json`，分组：

- Eyes · 20-20-20 / Neck & shoulders / Lower back · sitting
- Long break (optional) / Wrists (optional)
- General：snoozeMinutes、restartPolicy

字段：`*Enabled` 布尔、`*Interval` 整数（分钟）、`*Duration` 整数（秒）。
Rust 侧对范围做 clamp（眼睛/颈肩/腰背 1–240 分钟，长时间 30–480，手腕 10–240，
延后 1–60），schema 里同步写 `minimum`/`maximum`。修改间隔后把 `next_due`
限制在 `now + 新间隔` 内，立即生效，不等到旧的下次时间。

## 文案与语言

- 通知/状态栏：`host::locale()` 选择中英文。
- 清单/设置页：英文为源，`locales/zh-CN.json` 翻译。
- 概览：`description.md`（中文默认）+ `description.en.md`；市场索引会带
  `descriptionLocales`，英文搜索词也能命中。

## 风险

- `SystemTime::now()` 依赖 WASI 时钟；宿主提供时钟，但需要在真机验证。
- 通知是系统通知，不是全屏弹窗；用户可能忽略。v0.1 接受。
- 用户关闭 IDE 时不会提醒；这是设计限制，不引入常驻服务。
- 宿主 API 仍是预览版；升级 OpenIDEA 时整体替换 vendor SDK 并回归。
