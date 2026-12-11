# 上架与推广

## 定位

一句话：**写代码也要记得休息：20-20-20 护眼 + 颈肩/腰背提醒，纯后台、零网络。**

目标用户：每天长时间盯屏幕的开发者、设计师、运维、学生；OpenIDEA 用户优先。

差异点：

- 不是"又一个番茄钟"，而是**有依据的护理节奏**（眼睛/颈肩/腰背分开设）。
- **极度轻**：没有侧栏和面板，只有状态栏 + 通知；零网络权限。
- **合并提醒**：多项同时到期只弹一条，不骚扰。

## 市场条目

- 名称：`Micro Break 微休息`
- 分类：`tools`
- 关键词（简介/概览里原样出现）：`护眼`、`休息`、`颈椎`、`颈肩`、`久坐`、`腰背`、
  `20-20-20`、`break`、`eye`、`posture`、`sitting`、`wellness`
- 概览：中文 `description.md`，英文 `description.en.md`；首行就是一句话卖点。
- 图标：单色叶子线稿，和 IDE 主题一致（不用彩色方块）。

## GitHub README

必须有的元素：

1. 顶部一句话 + 一张**通知截图/GIF**（最重要的转化素材）。
2. 30 秒能看懂的默认节奏表 + 证据链接。
3. "零网络 / 不上传数据"的隐私说明。
4. 安装（市场搜索词）+ 设置截图。
5. 反馈渠道（Issues + 邮箱）。
6. 免责声明（不是医疗建议）。

GIF 脚本（15–25 秒）：

- 0–3s：状态栏 `休息 19分`；
- 3–8s：通知弹出（眼睛 + 颈肩 + 腰背合并）；
- 8–12s：点"开始休息"，出现"休息结束"；
- 12–18s：设置页勾选/改间隔；
- 18–22s：状态栏恢复倒计时。

## 发布渠道（按优先级）

1. **OpenIDEA 社区登记仓库**：`l0ng-ai/openidea-plugins` PR；合并后进默认市场。
2. **OpenIDEA 社区**：GitHub Discussions / Issues / 官方群（如果有）；发一条带 GIF 的介绍。
3. **中文开发者社区**：V2EX（分享创造）、掘金、少数派、知乎"程序员健康"话题、
   小红书（护眼/久坐/程序员）、B 站（1 分钟演示）。
4. **英文**：X/Twitter、Reddit（r/programming、r/IntelliJIDEA 类）、Hacker News
   （Show HN，等有截图/GIF 再发）。
5. **GitHub**：README 顶部加市场链接和 GIF；Release notes 写清楚"为什么是 20/30 分钟"。

## 内容角度

- "AI 帮你写代码，但不会帮你休息"：AI 时代反而更需要主动休息。
- "20-20-20 不是玄学"：引用 AOA/Mayo，附来源。
- "颈肩和腰背比眼睛更容易被忽略"：把三类提醒分开设。
- "为什么我不做番茄钟"：轻量、后台、合并提醒、零网络。
- 真实使用反馈：收集 issue/邮件，迭代文案和默认值。

## 发版流程（AI 全程操作）

每次行为变化：更新 `plugin/plugin.toml` 版本与 `change-notes` → `bash ship.sh "<提交信息>"`，
然后由 AI 按 `AGENTS.md` §六 继续完成发版，不需要用户打 tag 或点网页：

1. `git tag vX.Y.Z && git push origin vX.Y.Z`；
2. 等 GitHub Actions 的 `release.yml` 生成 `.oiplugin` + `SHA256SUMS.txt`；
3. 下载并核对 SHA-256 与包内 `plugin.toml` 的版本/`change-notes`；
4. 在本地 `D:\code\openidea-plugins-registry` 的 `plugins/luckone.microbreak.toml`
   末尾追加 `[[versions]]`（保留旧版本），提交并推分支；
5. 用 GitHub API 向 `l0ng-ai/openidea-plugins` 创建或更新 PR。

用户不需要点网页；只有平台权限限制（如 `requested_reviewers` 返回 404）才请用户操作。
私钥只在 `.secrets/luckone.key` 和 GitHub secret `PUBLISHER_KEY`，绝不提交或外发。

## 上架清单

- [ ] 市场登记 PR：`plugins/luckone.microbreak.toml` 追加版本（旧版本保留）
- [ ] 包 SHA-256 与 Release 的 `SHA256SUMS.txt` 一致
- [ ] GitHub Release + `SHA256SUMS.txt`
- [ ] README 截图/GIF
- [ ] 中英文概览
- [ ] Issues 模板（bug/feature）
- [ ] 首条 Release notes
- [ ] 监控下载量与 issue

## 原则

- 不夸大：不写"治疗/预防近视/矫正颈椎"；保留"不是医疗建议"。
- 不打扰：默认三项、合并通知；用户可以全部关掉。
- 不收集数据：零网络，隐私是卖点。
- 版本更新也走登记仓库 PR；维护者合并后市场在一小时内更新。
