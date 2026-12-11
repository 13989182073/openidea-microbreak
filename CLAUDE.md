# CLAUDE.md

本项目规范以 `AGENTS.md` 为唯一来源。

@AGENTS.md

## 快速提示

- 构建/测试：`bash build.sh`
- 改完必须 `bash ship.sh "<提交信息>"`（构建、测试、提交、推 GitHub 的 main 和 master）。
- 发版由 AI 全程操作：按 `AGENTS.md` §六 打 tag、等签名包、更新登记仓库并提 PR，不需要用户点网页。
- **只用 GitHub，不接 Gitee。**
- 纯后台插件：不要加侧栏、Web 视图或网络权限；只保留 `storage` + `events`。
- 计时用 `host::schedule` / `Event::Timer`；通知用 `host::notify_with_actions`。
- 默认间隔必须与 README 的证据表一致；不要写医疗承诺。
