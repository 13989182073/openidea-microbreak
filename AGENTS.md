# AGENTS.md

Micro Break for OpenIDEA 的开发规范。改代码、发布、排查问题都按本文执行。

---

## 零、强制规则：改完必须自动提交并推送（MUST）

任何一次改动（代码、设置、图标、文案、文档）在自测通过后，必须：

1. 行为有变化时更新 `plugin/plugin.toml` 的 `version` 与 `change-notes`
   （`rust/Cargo.toml` / `Cargo.lock` 同步）。
2. 运行 **`bash ship.sh "<提交信息>"`**：构建、测试、提交，并推送 GitHub 的
   `main` 与 `master`。**本项目只用 GitHub，不接 Gitee。**
3. 确认 `git status` 干净，两个分支指向同一个提交。
4. 回复里给出 commit hash、版本、测试结果和推送结果。

禁止：只改不提交、只提交不推送、`push -f`、提交 `.secrets/` / `rust/target/` /
`toolchain/`、推送失败还假装成功。推送失败必须如实报告。

---

## 一、项目是什么

OpenIDEA 的**纯后台**健康提醒插件：到点弹通知，提醒护眼、颈肩和腰背活动；
状态栏显示下次休息；一个设置页管理所有提醒项。没有侧栏、没有 Web 视图。

- 核心：Rust，编译为 `wasm32-wasip2`。
- 插件 id：`luckone.microbreak`；发布者：`luckone`。
- 仓库只推 GitHub：`https://github.com/13989182073/openidea-microbreak`。

### 目录

| 路径 | 作用 |
|---|---|
| `plugin/plugin.toml` | 清单：命令、状态栏、设置页、激活事件、能力 |
| `plugin/settings/general.json` | 设置页字段（间隔/时长/开关） |
| `plugin/locales/zh-CN.json` | 清单与设置文案的中文翻译 |
| `plugin/dist/plugin.wasm` | 构建产物 |
| `rust/src/lib.rs` | 全部逻辑：设置、调度、通知、状态栏、持久化 |
| `vendor/openidea-plugin/` | OpenIDEA Rust SDK（Apache-2.0，不随手改） |
| `docs/DESIGN.md` | 产品与调度设计 |
| `docs/PROMOTION.md` | 上架与推广清单 |

---

## 二、构建 / 测试 / 安装

```bash
bash build.sh
```

依次：`cargo test` → 编译 `wasm32-wasip2` → 复制到 `plugin/dist/plugin.wasm`。
本机没有独立工具链时会复用 `../openidea-stocker/toolchain/rust`；CI 用系统 Rust。

测试要求：

- 改调度、重启续计时、设置解析 → 必须补/跑 `cargo test`。
- 改通知文案/状态栏 → 至少检查编译；最好链接到 IDE 手动看一次通知。
- 改设置页 → 在 IDE 里打开 `设置 › 插件 › Micro Break` 确认字段和分组正常。

---

## 三、硬性约束

1. **核心必须是 Rust `wasm32-wasip2`**。不要用 Python / componentize-py：CPython
   组件超过宿主 32 个 core instance 的限制。
2. **不要加网络权限**。这个插件的卖点之一是零网络；只保留 `storage` 和 `events`。
3. **不要做成侧栏面板**。保持纯后台：状态栏 + 通知 + 设置页。
4. **计时用 `host::schedule` / `Event::Timer`**（API 1.21，空闲回收后仍保留）。
   不要自己起线程或轮询。
5. **通知用 `host::notify_with_actions`**；按钮只能引用清单里声明的命令
   （`take-break` / `snooze` / `disable-today`）。
6. **设置页字段**：新增字段必须同时改 `plugin/settings/general.json`、Rust 的
   `Settings::from_get`、`plugin/locales/zh-CN.json`，并在 Rust 里做范围 clamp。
7. **重启策略**：`smart`（未来到期保留、已过期重置）/ `reset`（每次启动重置）。
   `next_due` 用 Unix 毫秒持久化到 storage key `microbreak.state.v1`。
8. **文案**：中文/英文都写；通知和状态栏用 `host::locale()` 选择，清单/设置文案用
   `locales/` 目录。默认间隔要与 README 的证据表一致。
9. **不写医疗承诺**：不要出现"治疗/矫正/康复"等词；保留"不是医疗建议"的声明。
10. **许可证**：Apache-2.0；保留 `plugin/LICENSE`、`plugin/NOTICE`。

---

## 四、调度模型

- 每个护理项（eyes/neck/back/long/wrist）有 `enabled`、`interval`、`duration`。
- 只给启用的项排期；`next_due` 存在持久化状态里。
- 定时器只有一个 `tick`：每次醒来看最早到期的项；最多每 60 秒醒一次更新状态栏。
- 到点：收集所有已到期的项，**合并成一条通知**，然后把它们的 `next_due`
  推到 `now + interval`。
- `take-break`：用本次通知里最长的 `duration` 排一个 `break-end` 定时器，
  到点提示"休息结束"。
- `snooze`：把所有启用项的 `next_due` 往后推 `snoozeMinutes`。
- `disable-today`：`disabled_until = now + 24h`，取消定时器；状态栏显示"已暂停"。
- `toggle`：暂停/恢复；恢复时把已过期的项重置为 `now + interval`。
- 设置变化（`settings-changed`）：重新读取并重排。
- 重启：`smart` 保留未来的 `next_due`，已过期的重置；`reset` 全部重置。
  不会补弹"你错过了"的通知。

---

## 五、常见改动

### 加一个护理项

1. `Care` 枚举 + `key()` + 中英文提示；
2. `Settings::from_get` 加默认值/clamp；
3. `plugin/settings/general.json` 加一组字段；
4. `locales/zh-CN.json` 加翻译；
5. 单元测试：默认值、clamp、到期合并。

### 改默认间隔

只改 `Settings::from_get` 的默认值、`general.json` 的 `default`、README 证据表，
三处必须一致；不允许只改一处。

### 改通知文案

`Care::instruction()`（中英文）和 `t()` 调用；保持简短、可执行、不写医疗承诺。

---

## 六、发布

1. 改 `plugin/plugin.toml` 版本 + `change-notes`。
2. `bash ship.sh`。
3. 打 tag 并推 GitHub：`git tag v0.1.0 && git push origin v0.1.0`。
4. GitHub Actions 的 `release` workflow 用 `PUBLISHER_KEY` 签名打包并创建 Release。
5. 向 `l0ng-ai/openidea-plugins` 提 PR，追加版本（见 `docs/PROMOTION.md`）。

私钥在本地 `.secrets/luckone.key`（已 gitignore）；对应 GitHub secret
`PUBLISHER_KEY`。绝不提交或外发。

---

## 七、给 AI 的工作方式

1. 先读本文和 `docs/DESIGN.md`，再改代码。
2. 最小改动，不要顺手重构。
3. 改完必须 `bash ship.sh`；测试/推送失败如实报告。
4. 不确定的地方先问，不要擅自扩大范围（尤其不要加网络、侧栏、账号体系）。
