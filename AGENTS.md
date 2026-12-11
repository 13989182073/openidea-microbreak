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
5. **通知用 `host::notify_with_actions`**；按钮只能引用清单里声明的命令。
   弹窗只放**可逆、低代价**的操作（`take-break` / `snooze`）；`pause-hour` /
   `disable-today` / `resume` 这类重操作放状态栏菜单，不放进高频弹窗，避免误点。
   宿主会在按钮后追加「不再显示」链接（点了关闭整个插件通知组）且 API 去不掉，
   所以最后一个按钮放无害的 `ack`（知道了）当缓冲。
6. **设置页字段**：新增字段必须同时改 `plugin/settings/general.json`、Rust 的
   `Settings::from_get`、`plugin/locales/zh-CN.json`，并在 Rust 里做范围 clamp，
   schema 同步写 `minimum`/`maximum`。改间隔/开关后必须**立即生效**：把启用的
   `next_due` 限制在 `now + 新间隔` 内，不能继续等旧的下次时间。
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

## 六、发布（AI 全程操作，不需要用户点网页）

行为有变化、版本号递增并 `bash ship.sh` 之后，**AI 继续完成下面的发版与上架**；
用户不需要打 tag、等 GitHub Actions，或去登记仓库点网页。GitHub token 从本机
git 凭据管理器读取（只用于 GitHub API）；签名私钥不在仓库里，`.oiplugin` 由
GitHub Actions 用 `PUBLISHER_KEY` 自动签名。

1. **打 tag 并推送**（tag 必须等于 `plugin/plugin.toml` 的 `version`，且不能重复）：

   ```bash
   VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' plugin/plugin.toml | head -1)
   git tag "v$VERSION"
   git push origin "v$VERSION"
   ```

   GitHub Actions `release.yml` 会跑测试、编译、签名，并创建 Release。

2. **等待并校验签名包**（网络偶尔重置，用 15 秒间隔重试，最多约 10 分钟）：

   ```bash
   BASE="https://github.com/13989182073/openidea-microbreak/releases/download/v$VERSION"
   curl -fsSL -o "/tmp/luckone.microbreak-$VERSION.oiplugin" "$BASE/luckone.microbreak-$VERSION.oiplugin"
   curl -fsSL -o /tmp/SHA256SUMS.txt "$BASE/SHA256SUMS.txt"
   sha256sum "/tmp/luckone.microbreak-$VERSION.oiplugin"   # 必须与 SHA256SUMS 一致
   unzip -p "/tmp/luckone.microbreak-$VERSION.oiplugin" plugin.toml | head -8  # 核对版本/change-notes
   ```

3. **更新登记仓库**。本地 clone：`D:\code\openidea-plugins-registry`
   （`origin` = 你的 fork `13989182073/openidea-plugins`，
   `upstream` = `l0ng-ai/openidea-plugins`）：

   ```bash
   git fetch upstream
   git checkout -b "add-luckone-microbreak-$VERSION" upstream/main   # 已有同名分支则切换过去
   # 在 plugins/luckone.microbreak.toml 末尾追加一个 [[versions]]，保留旧版本；
   # version/package/sha256 必须与上面的 Release 完全一致。
   git add plugins/luckone.microbreak.toml
   git commit -m "Add luckone.microbreak $VERSION"
   git push origin "add-luckone-microbreak-$VERSION"
   ```

   - 不要动其他插件的未合并分支；clone 目录有未提交改动时先处理干净，
     不要 `checkout --force` 或丢弃别人的工作。
   - `publishers/luckone.toml` 已存在（公钥与 `.secrets/luckone.pub` 一致）；
     只有首次登记或更换密钥时才需要改。
   - 本仓库没有 `marketplace/` 模板，登记信息以登记仓库中的 TOML 为准。

4. **创建 / 更新 PR**（token 只在 shell 变量里，禁止 `echo`、写文件或提交）：

   ```bash
   token=$(printf 'protocol=https\nhost=github.com\n\n' | git credential fill | sed -n 's/^password=//p')
   # 新建 PR：
   curl -s -X POST -H "Authorization: Bearer $token" \
     -H "Accept: application/vnd.github+json" \
     https://api.github.com/repos/l0ng-ai/openidea-plugins/pulls \
     -d '{"title":"Add luckone.microbreak '"$VERSION"'","head":"13989182073:add-luckone-microbreak-'"$VERSION"'","base":"main","body":"..."}'
   # 已有 PR：PATCH /pulls/<number> 改 title/body；评审意见用
   # POST /issues/<number>/comments 回复。
   ```

   - 外部贡献者 token 调 `requested_reviewers` 会返回 404，这是权限限制；
     在 PR 评论里说明“已发布新版本，请复审”即可。
   - 登记仓库合并后索引重建，OpenIDEA 约一小时内并入市场。

**发版检查**：

- tag 与 `plugin/plugin.toml` 的 `version` 一致，Release 已生成；
- `.oiplugin` 的 SHA-256 与 `SHA256SUMS.txt` 一致；
- 包内 `plugin.toml` 的版本、`change-notes` 正确；
- 登记 PR 里的 `version` / `package` / `sha256` 与本地产物一致，旧版本条目未删。

**私钥红线**：本地 `.secrets/luckone.key`（已 gitignore），对应 GitHub Actions
secret `PUBLISHER_KEY`。绝不提交、绝不在聊天/截图里贴出；泄露时不要用旧密钥
背书新密钥，直接申请吊销。

**例外**：用户明确说“先别发版/先别提交/先别推送”时遵从用户指令，并在回复中
说明改动仍在本地或哪个分支。

---

## 七、给 AI 的工作方式

1. 先读本文和 `docs/DESIGN.md`，再改代码。
2. 最小改动，不要顺手重构。
3. 改完必须 `bash ship.sh`；测试/推送失败如实报告。
4. 不确定的地方先问，不要擅自扩大范围（尤其不要加网络、侧栏、账号体系）。
5. **发版与上架全程由 AI 操作**：按 §六 打 tag、等签名包、更新登记仓库和 PR。
   GitHub token 从本机 git 凭据管理器读取；只有平台权限限制（如
   `requested_reviewers` 返回 404）才请用户点网页。

---

## 八、新插件通用规范（MUST，复制到每个新插件）

**以后新建 OpenIDEA 插件都按本节执行，不要每次重新交代。** 新建时以本仓库为模板
（或复制本文件、`build.sh`、`ship.sh`、`toolchain/setup.sh`、`vendor/`、`.github/`、
`plugin/` 骨架），然后替换 id、名称、命令、设置和文案。

### 8.1 仓库与许可

- **只用 GitHub**，不用 Gitee；仓库名 `openidea-<plugin>`，public。
- Apache-2.0；包内保留 `plugin/LICENSE`、`plugin/NOTICE`。
- `.gitignore` 必须包含：`.secrets/`、`rust/target/`、`toolchain/rust|dl|unpacked|cargo-home/`、
  日志和临时文件。
- `AGENTS.md` + `CLAUDE.md` 随仓库提供；`ship.sh` 只推 GitHub 的 `main` 和 `master`。

### 8.2 清单与版本

- 插件 id：`luckone.<name>`，发布者 `luckone`；`engines.openidea = "^1.22"`。
- **版本从 1.0.0 开始**；每次行为变化按语义化版本递增，并更新 `change-notes`。
- `description` 一行、可搜索；`description-file = "description.md"`。
- 图标：20×20 单色 `#6C707E`，描边/填充写在**子元素**上（宿主会丢弃根元素属性），
  实心比细线更醒目。
- 能力最小化；在 `[capabilities.reasons]` 逐项说明用途；不需要网络就不要申请网络。

### 8.3 中英文（MUST，面向全球用户）

- `plugin/description.md`（中文默认）+ `plugin/description.en.md`（英文）；
  索引会带 `descriptionLocales`，英文关键词也能搜到。
- **插件详情页显示的是主文件 `description.md`**，所以 `description.md` 里也必须
  带一段完整英文概览（入口、功能、默认值、反馈），不能只在 `.en.md` 里写。
- `plugin/locales/zh-CN.json`：把**英文源字符串**（命令标题、设置分组/字段、
  能力理由、状态栏 tooltip）翻译成中文；运行时用 `host::locale()` 判断中英文。
- README 至少提供中文完整说明；英文概览/搜索词不能缺。
- **搜索关键词（MUST）**：`description.md` 和 `description.en.md` 末尾各写一行
  「搜索关键词 / Search keywords」，覆盖：功能同义词、身体部位、使用场景、
  常见英文缩写、中文口语说法。manifest 的 `description` 一行也要自然带上核心词。
  市场只索引名称、描述、分类，不写关键词很难被搜到。

### 8.4 入口与使用说明（MUST）

- **必须写清楚插件出现在哪里**：侧栏/工具窗口/状态栏/命令面板/通知。
  如果**没有侧栏**，要明确写“不会出现在侧边栏，入口在右下角状态栏”。
- 写清楚：怎么暂停/恢复、设置页路径、通知按钮各自做什么、首次使用步骤。
- 通知按钮只放可逆的低代价操作；「今天不再提醒」这类重操作放状态栏菜单，
  不和高频按钮挤在一起。
- 概览 `description.md/en.md` 里必须有这段入口说明；不能只靠 README。
- **必须带截图**：`docs/images/` 放 1–3 张 PNG（主界面/状态栏、通知、设置页），
  README 用相对路径嵌入；如果不是真机截图（是示意/模拟），图注写“界面示意”。
- 新插件如果入口隐蔽（状态栏、通知），截图和文字说明是硬性要求，不是可选。

### 8.5 联系方式（MUST）

每个插件的 README、`plugin/README.md`、`plugin/description.md` 和
`plugin/description.en.md` 都要有：

- GitHub Issues：`https://github.com/13989182073/<repo>/issues`
- 邮箱：`luck-one@qq.com`

### 8.6 发版规则（MUST）

1. 改完 → 更新版本/`change-notes` → `bash ship.sh "<提交信息>"`（构建、测试、
   提交、推 GitHub `main` + `master`）。
2. **发版与上架由 AI 全程操作，不需要用户点网页或手动打 tag**，按 §六 执行：
   - 打 tag `vX.Y.Z` 并推 GitHub；
   - GitHub Actions `release.yml` 用 `PUBLISHER_KEY` 运行
     `openidea-plugin pack --publisher luckone`，上传 `.oiplugin` + `SHA256SUMS.txt`；
   - 等待并核对包内签名/公钥/SHA-256；
   - 在登记仓库 `plugins/luckone.<name>.toml` 追加版本（保留旧版本），
     `publishers/luckone.toml` 仅首次/换密钥时改；
   - 用 GitHub API 提 PR 到 `l0ng-ai/openidea-plugins`（token 只在 shell 变量里）；
   - 维护者合并后，市场索引约一小时内更新。
3. **例外**：用户明确说“先别发版/先别提交/先别推送”时遵从用户指令，并在回复中
   说明改动仍在本地或哪个分支；不要自作主张扩大范围。
4. 旧版本条目要保留，方便旧 IDE 选择能加载的版本。
5. **私钥**：本地 `.secrets/luckone.key`，GitHub Actions secret `PUBLISHER_KEY`；
   绝不提交、绝不在聊天/截图里贴出。泄露时不要用旧密钥背书新密钥，直接申请吊销。

### 8.7 测试与质量

- Rust 单元测试覆盖调度、设置解析、重启策略、文案分支；改逻辑必须跑 `cargo test`。
- 真机验证通知、状态栏、设置页、定时器；汇报时如实说明跑了什么、结果如何。
- 核心必须是 Rust `wasm32-wasip2`；不要用 Python / componentize-py（32 instance 上限）。
- **多窗口（MUST）**：一个插件只保留**一个全局计时/状态**，不要按窗口重复计时；
  到点通知用最近聚焦窗口的 `Project::notify`，订阅 `editor-focused` / `file-opened` /
  `project-closed` 跟踪窗口，无项目上下文再回退全局通知。启用多窗口路由时先手动
  切换窗口验证一次，确认提醒只出现在当前项目。

### 8.8 推广（MUST）

每个插件都要有 `docs/PROMOTION.md`，至少包含：

- 一句话定位 + 目标用户 + 差异点；
- 中英文搜索关键词（名称/概览里原样出现；概览末尾必须有「搜索关键词」一行，
  覆盖功能、身体部位、场景、同义词、英文缩写）；
- 截图/GIF 计划（15–25 秒演示：入口 → 通知 → 设置 → 恢复）；
- 发布渠道：OpenIDEA 社区登记仓库、OpenIDEA Discussions、V2EX/掘金/少数派/知乎/
  小红书/B 站等；英文 X/Reddit/HN；
- 隐私/免责声明（如健康类插件必须写“不是医疗建议”）；
- 下载量/issue 反馈的跟踪方式。

### 8.9 新插件自查清单

- [ ] GitHub public、Apache-2.0、LICENSE/NOTICE
- [ ] id `luckone.<name>`、版本 1.0.0、engine ^1.22
- [ ] 中英文概览（主文件含英文段）+ locales + 运行时双语
- [ ] 概览末尾有中英文「搜索关键词」，manifest 描述带核心词
- [ ] 入口说明（含“没有侧栏”这类事实）+ 截图
- [ ] 联系方式（Issues + 邮箱）四处都有
- [ ] 单元测试通过、真机验证（含多窗口切换后提醒窗口正确）
- [ ] `docs/PROMOTION.md`
- [ ] `bash ship.sh` 推送 GitHub main/master
- [ ] 发版与登记 PR 由 AI 全程操作（tag → 等签名包 → 登记仓库 PR，见 §六/§8.6）
