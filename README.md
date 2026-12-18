<p align="center">
  <img src="apps/tauri/src-tauri/icons/icon.png" alt="SkillMate" width="128" />
</p>

<p align="center">
  <a href="https://github.com/yuluod/SkillMate/actions/workflows/tauri-ci.yml"><img src="https://github.com/yuluod/SkillMate/actions/workflows/tauri-ci.yml/badge.svg?branch=main" alt="Tauri CI" /></a>
  <a href="https://github.com/yuluod/SkillMate/actions/workflows/nsh-ci.yml"><img src="https://github.com/yuluod/SkillMate/actions/workflows/nsh-ci.yml/badge.svg?branch=main" alt="NSH CI" /></a>
  <a href="https://github.com/yuluod/SkillMate/actions/workflows/tauri-release.yml"><img src="https://github.com/yuluod/SkillMate/actions/workflows/tauri-release.yml/badge.svg" alt="Release" /></a>
  <a href="https://github.com/yuluod/SkillMate/releases/latest"><img src="https://img.shields.io/github/v/release/yuluod/SkillMate?sort=semver" alt="Latest release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/yuluod/SkillMate" alt="License" /></a>
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows%20%7C%20Linux-59636e" alt="macOS, Windows and Linux" />
</p>

<p align="center">
  简体中文 · <a href="README.en.md">English</a>
</p>

# SkillMate

[下载安装包](https://github.com/yuluod/SkillMate/releases/latest) · 从 0.3.0 起，首次安装或升级原桌面版请选择 **SkillMate-Tauri** 正式版。体验原生界面请选择 **SkillMate-NSH** 预览版。两者分别保存数据，请勿共用统一库目录。

SkillMate 是一个跨平台的 **AI Skills 管理器**，用于统一盘点、添加、接管、启用和维护散落在不同 AI 编程工具中的目录型 Skills。

它不试图替代每个 Agent 自己的插件系统，而是解决更基础的问题：同一个 Skill 从哪里来、由谁管理、在哪些平台和项目中生效，以及如何避免多份复制带来的内容漂移。

## 功能概览

- 统一库管理主副本，按平台和项目显式启用
- 盘点外部 Skills，识别重复与漂移，支持接管或忽略
- 从模板创建 Skill，检查结构与静态风险
- 手动或定时检查更新，预览确认后更新，并支持快照回滚
- 用标签、场景、清单和 Git 备份组织与迁移配置

## 为什么需要 SkillMate

Claude Code、Codex、Gemini CLI、Cursor 等工具使用不同的全局目录和项目目录。手工复制同一个 Skill 很容易产生以下问题：

- 不知道当前项目实际加载了哪一份 Skill
- 同名 Skill 在项目级和全局范围相互覆盖
- 同一份能力散落在多个目录，内容逐渐不一致
- Git、外部 CLI 和手工目录的更新责任混在一起
- 更换电脑或项目时难以复现原有组合

SkillMate 用一份受管主副本和显式启用关系整理这些内容，同时保留对外部安装内容的可见性。

它与 `npx skills` 不是竞争关系：安装可以继续交给 skills CLI，SkillMate 负责识别这些内容、展示归属和启用位置。指向 `.agents/skills` 主副本的链接会被标记为外部安装器管理；项目根目录存在 `skills-lock.json`，或同一作用域内的平台发现目录存在指向主副本的链接时，`.agents/skills` 下的实体副本也会被识别。全局探测包含平台兼容目录，项目探测只使用项目目录约定。更新仍使用原命令。

## 核心模型

SkillMate 将 Skill 的生命周期拆成几个含义明确的动作：

- **添加**：从 Git、本地目录或 Claude Marketplace 解析内容，复制到 SkillMate 统一库，不选择平台或项目
- **接管**：把现有 Agent 目录中的实体 Skill 加入统一库，再将原位置替换为受管目录连接
- **启用**：从统一库向某个平台的全局目录或项目目录创建目录连接
- **停用**：移除启用位置，统一库中的主副本保持不变
- **删除**：删除 SkillMate 管理的主副本；普通删除先进入自有垃圾箱并提供 120 秒撤销，应用意外退出后重启仍可在窗口内恢复

```mermaid
flowchart TB
    source["Git · 本地目录 · Marketplace"] -->|添加| library
    template["名称与描述"] -->|从模板创建| library
    external["现有外部实体 Skill"] -->|预览并确认接管| library
    library[("SkillMate 统一库<br/>内容 · 来源 · 更新状态")]
    library -->|全局启用| global["Agent 全局目录<br/>受管目录连接"]
    library -->|项目启用| project["项目 Skill 目录<br/>受管目录连接"]
    library -. 接管后替换原位置 .-> original["原位置<br/>受管目录连接"]
```

图中箭头表示操作流程；各启用位置通过目录连接指向统一库主副本。忽略仅隐藏外部条目，不移动文件，也不改变管理归属。

统一库负责内容、来源和更新状态，Agent 目录只表示“在哪里启用”。SkillMate 不会自动接管或覆盖外部内容，接管必须由用户发起并确认写入计划。

## 支持的平台与目录

| 平台 | 默认全局启用目录 | 其他发现目录 | 项目目录 |
| --- | --- | --- | --- |
| Claude Code | `~/.claude/skills` | — | `.claude/skills` |
| Codex | `~/.agents/skills` | `~/.codex/skills` | `.agents/skills` |
| OpenClaw | `~/.openclaw/skills` | `~/.agents/skills` | `skills` |
| Gemini CLI | `~/.gemini/skills` | `~/.agents/skills` | `.gemini/skills` |
| Cursor | `~/.cursor/skills` | — | `.cursor/skills` |
| OpenCode | `~/.config/opencode/skills` | — | `.opencode/skills` |
| GitHub Copilot | `~/.copilot/skills` | — | `.github/skills` |
| Devin | `~/.config/devin/skills` | `~/.codeium/windsurf/skills`、`~/.codeium/windsurf-next/skills`、`~/.codeium/windsurf-insiders/skills`、`~/.agents/skills` | `.devin/skills` |
| DeepSeek Harness | `~/.dsh/skills` | `~/.agents/skills` | `.dsh/skills` |
| ZCode | `~/.zcode/skills` | `~/.agents/skills` | `.zcode/skills` |
| Kimi Code | `~/.kimi-code/skills` | `~/.agents/skills` | `.kimi-code/skills` |
| Grok Build | `~/.grok/skills` | — | `.grok/skills` |
| Pi | `~/.pi/agent/skills` | `~/.agents/skills` | `.agents/skills` |
| Oh My Pi | `~/.omp/agent/skills` | `~/.agents/skills` | — |
| Hermes Agent | `~/.hermes/skills` | — | `.hermes/skills` |
| CodeBuddy | `~/.codebuddy/skills` | — | `.codebuddy/skills` |
| Antigravity | `~/.gemini/config/skills` | `~/.gemini/antigravity/skills`、`~/.gemini/antigravity-cli/skills` | `.agents/skills` |

SkillMate 会同时扫描平台声明的发现目录。项目核验功能会把项目级与全局内容合并，并按项目优先原则展示推断可见的 Skills 和被同名内容覆盖的数量。这是基于目录约定的推断，不代表 Agent 运行时已加载这些内容。Cursor、Gemini CLI、GitHub Copilot、OpenCode、Kimi Code、Hermes Agent 与 Oh My Pi 的项目核验还会额外扫描共享的 `.agents/skills` 目录（上游 Agent Skills 目录约定）；Pi 与 Antigravity 的项目级技能目录本身就是 `.agents/skills`（官方约定）。启用写入仍以表中的项目目录为准。

Windows 优先使用目录符号链接；此方式需要开启开发者模式，或让 SkillMate 进程具备创建符号链接的权限。启用和接管预览会在独立临时目录中探测目录符号链接能力；符号链接不可用时自动探测 NTFS junction 作为回退（不需要特权，但要求启用位置与统一库都位于本地卷，不支持网络路径，且部分工具遍历时表现为跟随目标）。两种方式都不可用时以 `directory_symlink_unavailable` 阻止执行，不修改已有 Skill 内容；junction 回退会在预览动作中显式标注。检测成功缓存 30 秒，失败缓存 2 秒；修复权限后请稍等并重新预览，若仍失败请检查系统临时目录权限。探针不验证实际启用目录的文件系统和访问权限，执行时仍会实际创建链接并在失败时回滚。仅添加到统一库不需要此权限。

## 来源、管理者与更新责任

“内容来源”“当前管理者”和“更新方式”是三个不同概念，SkillMate 会分别展示：

| 场景 | 内容来源 | 管理者 | 更新方式 |
| --- | --- | --- | --- |
| SkillMate 添加的 Git Skill | GitHub / Git | SkillMate | SkillMate 检查并更新 |
| SkillMate 添加的本地 Skill | 本地目录 | SkillMate | 手工维护 |
| `npx skills` 安装的 Skill | 外部 CLI | skills CLI | 使用 `npx skills update` 更新 |
| npm / pip 等外部工具安装的 Skill | 外部 CLI | 原安装器 | 使用原安装器更新 |
| Agent、插件或用户手工放置的 Skill | Git / 本地 / 未知 | 外部或手工管理 | 外部工具或手工维护 |
| 用户显式接管后的 Skill | 保留原来源 | SkillMate | 按可重建来源决定 |

SkillMate 不会因为“发现了一个目录”就宣称拥有它。只有加入统一库并完成登记的内容，才会被视为 SkillMate 受管内容。

## 主要功能

### 盘点与项目核验

- 扫描所有受支持平台的全局 Skill 目录
- 从概览、启用位置或应用场景页选择项目目录，按目录约定核验各平台可见的 Skills
- 成功核验后保存最近项目，可固定常用项目；记录仅保存在本机，移除记录不会删除项目文件
- 启用 Skill 或场景时预填当前项目，确认前仍可选择平台与全局／项目范围
- 区分项目级、全局、同名覆盖和共享发现目录
- 技能库按逻辑 Skill 归一为一行：同一主副本的多平台启用合并显示，详情栏可按启用位置逐个停用
- 技能库在列表内搜索、排序，按全部、未启用、可更新和需处理筛选；桌面默认展示首个可见 Skill 的详情，小屏点击后切换至详情
- 对确定不需要 SkillMate 管理的外部条目可「忽略」：仅在本机登记隐藏，默认列表不再显示，可在「已忽略」视图一键撤销；概览计数、重复与内容漂移提醒同样遵循忽略集合；部分副本被忽略后，按剩余副本重新分类，少于两个副本时不再提醒。忽略不删除文件、不修改登记、扫描仍完整执行，受管内容不提供忽略，导出清单也不携带忽略记录
- 搜索除名称与描述外还匹配 `SKILL.md` 正文：实时读取主副本、命中行附带文件与行号摘录；库规模超过 1000 条时自动退化为仅匹配名称与描述并提示
- 技能库的「启用到…」在右侧选择平台与全局／项目范围，预览文件计划后确认；返回详情不会执行启用
- 概览显示外部管理数量与来源失联项
- 展示内容来源、管理者、更新方式和启用平台
- 汇总结构问题、静态风险、本地修改、内容差异和扫描诊断
- 识别散落在多个平台目录的同名 Skill：内容一致的重复组给出「接管一个、启用到其余」的收敛建议，内容不一致的组提供跨平台同步入口；重复识别只基于名称与内容指纹，不基于平台推断，SkillMate 不自动合并或删除任何副本

### 结构与安全检查

- 按 Agent Skills 规范识别大小写精确的 `SKILL.md`
- 校验 YAML frontmatter、必填 `name` / `description`、名称格式和目录名一致性
- 读取 `compatibility`、`license`、`metadata`、`allowed-tools` 等可选字段
- 识别 `references/`、`scripts/`、`assets/` 等资源目录
- 检查脚本、依赖清单、软连接、隐藏文件、网络访问和环境变量引用
- 对 `SKILL.md` 正文（frontmatter 除外）做低置信注入启发式提示：覆盖系统指令、疑似数据外泄、要求关闭安全检查、疑似编码载荷
- 使用 `符合规范`、`需要修复`、`非 Skill` 区分结构状态

静态检查只用于预览和安装决策。注入启发式是非阻断提示，不进入安装策略的阻断清单；安装或更新预览中逐条列出命中行，确认无害后可标记「已审阅」。审阅按内容指纹登记，同一写法在任何 Skill 中只提示一次，正文改动后会重新提示。SkillMate 不执行 Skill 中的脚本，也不会为了识别来源而运行第三方安装命令。

### 添加来源

#### Git 仓库

支持普通仓库地址、GitHub shorthand、GitHub tree URL，以及 `#ref:path` 子目录语法：

```text
https://github.com/example/skills.git
example/skills
https://github.com/example/skills.git#main:skills/writer
https://github.com/example/skills/tree/main/skills/writer
```

Git 预览会临时克隆仓库。添加后不会保留 `.git`、`.hg`、`.svn`，但会单独记录仓库、引用、子目录和已安装提交，用于后续检查与更新。

如果仓库中包含多个 Skills，必须显式选择需要添加的目录。

#### 本地目录

本地单 Skill 目录可以直接添加。包含多个 Skills 的目录同样需要显式选择，SkillMate 只复制选中的内容。

#### Claude Marketplace

高级来源中可以使用：

```text
plugin
plugin@marketplace
```

SkillMate 会读取本机 Claude Marketplace 清单，将插件解析为本地目录或 Git 来源，再进入同一套结构预览、风险检查和写入计划。来自 npm 的 Marketplace 插件会明确提示使用原安装器，SkillMate 不会执行 npm 安装。

技能库中的 [skills.sh](https://skills.sh/) 和 GitHub Repository Search 只负责发现来源，真正添加时仍会经过完整检查。结果中的「已添加」表示统一库内已存在同一 Git 来源的受管登记（含接管保留的原始来源）：GitHub 结果以整仓为粒度，skills.sh 结果再按仓库内子目录区分；仅扫描到的外部只读条目不算已添加。

### 接管外部 Skill

扫描到的外部实体目录默认只读。用户可以选择“接管”，流程为：

1. 检查目录所属平台和全局 / 项目范围
2. 生成来源、结构、安全策略和文件动作预览
3. 将内容复制到统一库
4. 将原实体目录替换为指向主副本的受管连接
5. 迁移来源与更新状态

Git 仓库中的嵌套 Skill 会保留相对仓库根目录的子路径，避免后续更新错误地指向整个仓库。已保存场景中的原路径会迁移到统一库主副本；任一步失败都会尝试恢复原目录、场景引用和相关登记信息。

### 转为项目独立副本（可选）

默认启用方式仍是指向统一库的目录连接，不会自动复制到项目。需要将 Skill 文件随项目提交到 Git 时，可在“启用位置”的项目核验中输入项目路径，展开对应 Agent，选择项目受管链接旁的“转为项目副本”，查看计划后确认转换。

转换只替换当前项目链接，保留统一库主副本和其他启用位置。实体副本解除当前位置的受管登记，保留来源信息和标签，后续由项目自行维护，不再跟随统一库更新；扫描不会自动重新接管它。外部链接、全局链接和已有实体目录不提供此操作。

转换复用结构校验、安全策略和事务恢复。主副本含内部链接、扫描不完整，或内容在预览后改变时，会拒绝执行；复制或登记失败会恢复原链接和受管状态。

### 统一库位置

默认统一库位于系统应用数据目录下的 `skillmate/skills`。设置页可以修改统一库位置，也可以使用环境变量：

```text
SKILLMATE_LIBRARY_DIR=/absolute/path/to/skills
```

约束如下：

- 必须使用绝对路径
- 只有当前统一库和目标目录都为空时才能更换
- 不能位于任何 Agent 的全局 Skill 发现目录内
- 环境变量生效时，设置页只读

这些限制用于避免已有启用连接失效，也避免“添加到库”意外等同于“全局启用”。

技能库页提供「新建 Skill」：输入名称与描述即可生成符合规范的 `SKILL.md` 骨架并直接入库，创建过程中实时跑同一套结构校验（名称格式、目录名一致性、描述必填），不合法输入不会产生半成品目录；创建完成后可立即「启用到…」。模板是纯静态骨架，不包含模型生成内容。

### 更新

- SkillMate 管理且来源可重建的 Git Skill 支持检查、预览并确认更新
- 可选的定时检查（设置页「应用更新」页签，默认关闭，可选每天/每周）：应用运行期间到期后静默调用与手动检查相同的批量检查，覆盖完整可检查库存，不受搜索、标签或场景筛选影响；只刷新更新状态与「可更新」计数，不自动安装；检查会访问各 Skill 的上游 Git 远端，失败时静默保留上次结果
- Git 仓库子目录与固定引用会保留在来源记录中
- 本地来源只检查原始位置是否仍可用，不执行自动更新
- `legacy_npm` / `legacy_pip` 只用于识别历史来源和提示原更新方式
- 外部内容保持可见，但由原安装器或用户维护

点击“预览更新”可查看当前与上游提交、已登记的启用位置，以及新增、删除、修改文件的前后内容。连接到主副本的位置会跟随更新，独立项目副本不受影响；未登记的外部链接不在影响列表中。失联的受管位置需要先修复或停用，再重新预览。

差异最多列出 200 个文件；仅显示 8 KiB 以内的 UTF-8 文本，每侧文本总量不超过 64 KiB。二进制、大文件和超出显示额度的内容会标明省略，计划校验仍使用完整内容指纹。扫描超过 10,000 个文件、256 MiB 内容或 32 层目录时会停止并报错。

更新前会重新执行安全策略。内容、上游提交、启用关系或策略在预览后变化时，旧计划令牌会失效。执行时先下载并验证快照，下载期间旧主副本和启用链接保持可读，再通过本地文件操作替换内容。更新复用事务恢复，库文件、来源登记及相关启用位置的受管状态一起提交；失败时尝试一起恢复。

更新成功后，被替换的旧版本会作为「更新快照」保留（每个 Skill 最多保留最近 2 个版本），详情页显示「可回滚」与来源版本，可预览并确认回滚到上一版本。回滚同样走预览-计划令牌-事务路径：列出将恢复的文件与受影响的启用位置，受管启用位置跟随回滚，独立项目副本不跟随；被替换下来的当前版本也会保留为快照，因此回滚本身可逆（可再次回滚「前进」）。回滚受当前安装策略与结构规范约束，旧快照不再符合时拒绝执行。快照库超过上限由启动清理兜底；快照保留失败（如快照库不可写）时放弃保留并在结果中提示，不影响更新本身，也不会阻断其他操作。

```mermaid
flowchart TB
    check["手动检查 / 应用运行期间定时检查"] --> available["发现可用更新"]
    available --> preview["预览差异与影响范围"]
    preview -->|确认并通过校验| update["更新统一库主副本"]
    update --> current["新版本生效<br/>受管启用位置跟随"]
    update --> snapshot[("保留旧版本快照<br/>每个 Skill 最多 2 个")]
    snapshot --> rollback["预览回滚与当前策略校验"]
    rollback -->|确认| restore["恢复上一版本<br/>当前版本保留为快照"]
```

检查只刷新更新状态；更新与回滚均需用户确认。快照保留失败时会明确提示，不能保证该次更新可回滚。

### 应用更新

SkillMate 可以通过 GitHub Releases 和 Tauri updater 检查、验证并安装应用更新。设置页支持启动时自动检查；发现新版本后，可以直接从提示中安装，也可以暂时忽略本次安装提示。

### 组织、场景与迁移

- **标签**：为 Skill 添加标签并筛选
- **应用场景**：按写作、开发、审查等任务保存一组 Skills。“查看组合”用于筛选；“启用此场景”打开批量启用预览，所有条目须已入库，缺失或外部内容须先添加或显式接管。
- **批量启用**：在技能库多选或直接启用场景，统一选择平台及全局／项目范围，检查文件计划后确认。保留已连接到同一主副本的受管位置，只补齐缺失位置，不会自动停用其他 Skills；每个目标独立执行事务，部分失败会报告已完成与失败的条目，可重新预览后重试。
- **导入 / 导出**：导出标签、应用场景和受管 Skill 清单，导入前预览变化
- **Git 备份**：把明确登记的受管内容快照到本地 Git 仓库，并可推送远端
- **SkillMate manifest**：使用 `skillmate.toml` 以 `install` / `keep` / `remove` 计划对齐目标状态
- **环境快照**：保存一组 Skill 来源组合，支持预览、应用和一次性回滚

项目级受管 Skill 可以导出到项目根目录的 `skillmate.toml`。清单会记录来源、目标平台、固定引用和内容哈希；重新应用时只对齐同一项目，不影响全局或其他项目。

## 命令行

[smcli](apps/cli/) 在 `apps/cli` 独立构建，默认使用与桌面版相同的 `skillmate` 数据目录，目前不随 Tauri 安装包分发。NSH 预览版使用独立的 `skillmate-nsh` 数据目录。

在仓库根目录运行 `cargo install --locked --path apps/cli`，即可将命令安装到 Cargo 的二进制目录。仅开发 CLI 时无需 Node.js、Tauri 或 NSH。可先用 `cargo run --locked --manifest-path apps/cli/Cargo.toml -- --help` 查看命令。

```text
smcli scan [--json]
smcli list [--json]
smcli project <项目目录> [--json]
smcli doctor [--json]
smcli add <来源> [--source git|local|claude_marketplace] [--skill <相对路径>]... [--plan-token <令牌>] [--json]
smcli enable <统一库Skill目录> --assistant <Agent> [--project <项目目录>] [--plan-token <令牌>] [--json]
smcli adopt <Skill目录> --assistant <Agent> [--project <项目目录>] [--plan-token <令牌>] [--json]
smcli maintain [--json]
smcli library [--set <绝对路径>] [--json]
smcli agent-skill [--install <Skills根目录>]
smcli plan <skillmate.toml> [--json]
smcli verify <skillmate.toml> [--json]
smcli apply <skillmate.toml> --plan-token <令牌> [--json]
```

`add`、`enable` 和 `adopt` 采用两阶段写入：第一次运行生成计划，确认后重复原命令并附带输出的 `plan-token`。声明式流程先运行 `plan`，再把令牌交给 `apply`。来源、目标、策略或当前状态变化后，旧令牌会失效。

示例：

```bash
# 先预览
smcli add example/skills --skill skills/writer

# 确认后重复原参数并附带令牌
smcli add example/skills --skill skills/writer --plan-token <令牌>

# 查看某个项目中各 Agent 实际生效的 Skills
smcli project /path/to/project

# 将统一库中的 Skill 启用到 Codex 项目
smcli enable /path/to/library/writer --assistant Codex --project /path/to/project
```

`agent-skill --install` 可以把随应用提供的 SkillMate Agent Skill 安装到指定 Skills 根目录；如果目标已经存在，包括断开的软连接，命令会拒绝覆盖。

`doctor` 是只读健康自检，复用与应用概览同一批扫描结果：输出断链启用位置、失联来源、结构不合格、本地修改、外部管理条目、目录链接能力等分类清单，每条附建议动作；退出码 `0` 表示健康、`1` 表示有告警、`2` 表示有错误，适合 CI 前置检查与脚本集成。

## 可靠性与数据边界

- 文件系统、SQLite 和 sidecar 状态通过补偿式事务协调，失败时执行回滚并报告未完成步骤
- 写入操作使用绑定来源、目标和当前状态的计划令牌，避免执行过期计划
- SkillMate 只自动修改自己明确登记的受管内容
- 已存在的外部目标会阻止启用，不会被静默覆盖
- 受管内容发生本地修改时，破坏性操作会被阻止或要求重新确认
- 普通删除进入 SkillMate 自有垃圾箱，恢复时不会覆盖原路径中新出现的内容
- Windows、macOS 和 Linux 使用各自的安全路径与目录连接处理

Git 备份只保存受管 Skill 内容，不是完整应用恢复。快照不包含数据库、标签、应用场景、环境快照、sidecar、运行时缓存或目录连接，并会排除常见凭据与密钥文件。

为保证提交内容和安全扫描结果一致，Git 备份直接提交已经验证的 Git tree。Git clean filter 会生效，但不会执行提交 hooks，也不会自动应用 `commit.gpgSign`。

## 当前边界

SkillMate 当前专注于目录型 Agent Skills，暂不提供：

- VS Code、Cursor、Windsurf、Zed 等整包扩展管理
- npm / PyPI 第三方安装入口
- MCP 配置与服务器管理
- 团队私有 Registry 与账号同步
- 模型驱动的自动安装决策

规则无法识别的自然语言或复杂输入可能显示“可用模型辅助识别”，但当前版本不会自动调用模型 API。

## 本地开发

默认桌面端仍使用 Tauri。仓库也提供共享 Rust Core 的 [NSH 预览客户端](apps/nsh/README.md)。安装 NSH CLI 0.10.0 后运行 `pnpm dev:nsh`。预览版使用独立的 `skillmate-nsh` 数据目录，两个客户端仍会访问同一批助手目录。请勿将两者的统一库指向同一路径。

两个客户端分别位于 `apps/tauri/` 和 `apps/nsh/`，共享 `crates/skillmate-core/`。根目录的 `pnpm dev` 和 `pnpm build` 默认调用 Tauri。也可以明确运行 `pnpm dev:tauri` 或 `pnpm dev:nsh`。独立测试与统一发布方式见[贡献指南](CONTRIBUTING.md#客户端开发与发布)。

需要 Node.js 26.x LTS、pnpm 12.18.0、Rust，以及当前系统对应的 [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/)。
Node.js、Corepack 与 pnpm 的配置步骤见[开发环境](CONTRIBUTING.md#开发环境)。

```bash
pnpm install --frozen-lockfile
pnpm dev
```

测试和构建：

```bash
pnpm test
pnpm build
```

## 获取与项目信息

- [下载 Releases](https://github.com/yuluod/SkillMate/releases)
- [GNU AGPL v3 或更高版本](LICENSE)
- [安全策略](SECURITY.md)
- [参与贡献](CONTRIBUTING.md)
