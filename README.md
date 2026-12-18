# Micro Break 微休息

> 轻量的久坐与用眼休息提醒。按 20-20-20 法则护眼，并提醒颈肩、腰背起身活动。
> 纯后台，不占侧栏：只有状态栏一行字和到点的通知。

OpenIDEA 插件。适合每天长时间盯着屏幕写代码 / 看文档的人。

## 在哪里找到它

**它不会出现在左侧边栏。** 安装后入口在**右下角状态栏**：

![状态栏里的 Micro Break](docs/images/mb_status.png)

点击状态栏项打开操作菜单（开始休息 / 延后 / 暂停 1 小时 / 今天不再提醒 / 恢复 / 设置）；
到点会弹出带按钮的通知：

![休息通知](docs/images/mb_notification.png)

设置：`设置 › 插件 › Micro Break › Reminders`：

![设置页](docs/images/mb_settings.png)

> 截图为界面示意，实际颜色和位置会随 IDE 主题和版本略有差异。

> 注意：通知右上角的 **×** 只关闭当前这一条；旁边的「**不再显示**」是 IDE 自带的通知分组
> 开关，点了会关闭**所有插件通知**（不是只关这一条）。误点后在
> `设置 › 通知`（`Settings › Notifications`）里把 Plugins 的显示方式改回气泡（Balloon）即可。

## 它做什么

到点时弹一条**带按钮**的置顶通知，而不是一个需要你打开的面板：

```
该休息一下了
• 眼睛：看向 6 米外 20 秒（20-20-20 法则），顺便多眨几下眼。
• 颈肩：缓慢转头、侧屈，各保持 15–30 秒，不要用力过猛。
• 腰背：站起来走 2 分钟，做几次腰背伸展。

[开始休息]  [延后 5 分钟]  [知道了]
```

「知道了」只是关闭弹窗，没有其他效果；它放在最后，是为了把 IDE 自带的「不再显示」
链接隔开，避免误点。暂停 1 小时、今天不再提醒、恢复提醒都收进状态栏菜单。
状态栏会显示下次休息还有多久（如 `休息 19分`）。

上一条提醒还没处理时，后续到点不会再叠新弹窗（避免离开电脑一晚堆出一屏通知）；
点通知按钮、回到编辑器或保存文件后恢复正常提醒。

## 默认节奏有依据，不是拍脑袋

| 项目 | 间隔 | 单次 | 依据 |
|---|---|---|---|
| 眼睛 | 20 分钟 | 20 秒，看向 6 米外，多眨眼 | [AOA 20-20-20](https://www.aoa.org/AOA/Documents/Healthy%20Eyes/Digital_eyestrain.pdf)、[Mayo Clinic](https://www.mayoclinic.org/diseases-conditions/eyestrain/diagnosis-treatment/drc-20372403) |
| 颈肩 | 30 分钟 | 30 秒，转头/侧屈各 15–30 秒 | [Mayo Clinic](https://communityhealth.mayoclinic.org/featured-stories/sitting-stretches/)、[NHS](https://www.cuh.nhs.uk/patient-information/neck-exercises-and-advice/)、[微休息综述](https://www.tandfonline.com/doi/epdf/10.1080/23311916.2022.2026206) |
| 腰背 | 30 分钟 | 2 分钟，起身走动 | [EU-OSHA](https://osha.europa.eu/en/file/122335/download?token=ZRnS15GW)、[主动休息 RCT](https://link.springer.com/article/10.1186/s12891-024-08186-3) |
| 长时间休息 | 每 2 小时（默认关） | 10 分钟 | AOA、EU-OSHA |
| 手腕 | 45 分钟（默认关） | 20 秒 | 常见 RSI 建议 |

三项可以单独勾选；同时到期会合并成一条通知，不会连续弹窗。

**证据边界**：眼睛的 20-20-20 是广泛采用的临床建议；颈肩方面，2025 年
[Cochrane 综述](https://doi.org/10.1002/cca.4730)认为"额外休息预防颈背痛"的证据确定性很低，
也没有公认的最优频率。所以本插件只做**提醒你动一动**，不是医疗建议；疼痛持续或加重请就医。

## 简洁

- 没有侧栏、没有仪表盘、没有统计图表。
- 只有：状态栏一行字 + 到点通知 + 一个设置页。
- 弹窗只留「开始休息 / 延后」，点错也没有严重后果；重操作都在状态栏菜单里明确选择。
- 零网络权限：不联网、不上传数据，只在本机记住提醒时间。
- 关闭 IDE 后按关闭时长**智能续计时**（短时间关闭接着计时，长时间关闭重新计时）。
- 开多个项目窗口时只保留一个全局计时；提醒会出现在你**最近使用的项目窗口**，
  不会弹到另一个项目里。

## 安装

- **插件市场**：OpenIDEA `设置 › 插件 › 插件市场`，搜索 `Micro Break` / `休息` /
  `护眼` / `break`。
- **本地开发**：见 [AGENTS.md](AGENTS.md)。插件 id 为 `luckone.microbreak`。

## 设置

`设置 › 插件 › Micro Break › Reminders`：

- 眼睛 / 颈肩 / 腰背 / 长时间休息 / 手腕：单独启用，改间隔和时长
- 改完间隔立即按新间隔重新计时，不用等旧的那次提醒
- 延后时长
- 重启 IDE 后：智能续计时 / 每次重新计时

## 反馈

- GitHub Issues：https://github.com/13989182073/openidea-microbreak/issues
- 邮箱：luck-one@qq.com

## 开发

```bash
bash build.sh   # 单元测试 + 编译 wasm + 安装到 plugin/dist
```

插件核心是 Rust（`rust/src/lib.rs`），编译成 `wasm32-wasip2` 组件；没有 Web 视图。
计时用 `host::schedule`，通知用 `host::notify_with_actions`，状态栏用
`host::set_status_item`。详见 [docs/DESIGN.md](docs/DESIGN.md) 与 [AGENTS.md](AGENTS.md)。

## 搜索关键词

休息提醒、久坐提醒、护眼提醒、用眼疲劳、眼睛干涩、20-20-20 法则、颈肩拉伸、
颈椎放松、腰背伸展、站立活动、微休息、番茄钟、番茄工作法、定时提醒、桌面通知、
程序员健康、办公健康、防久坐、手腕拉伸、中英文界面。

Break reminder, micro break, eye strain, eye fatigue, eye care, dry eyes,
20-20-20 rule, posture, neck, shoulders, lower back, sitting, stand up,
stretch reminder, pomodoro, timer, notification, wellness, developer health,
office health, RSI, wrist, productivity, focus, bilingual.

## 许可证

Apache-2.0，见 [plugin/LICENSE](plugin/LICENSE) 与 [plugin/NOTICE](plugin/NOTICE)。
