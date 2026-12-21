# 参与贡献

感谢你改进 SkillMate。提交改动前，请先确认问题范围明确，并尽量保持 diff 小而完整。

## 开发环境

默认使用 Tauri。开发 [NSH 客户端](apps/nsh/README.md) 另需 NSH CLI 0.10.0。Tauri、NSH 和 CLI 通过 Cargo 路径依赖复用 `crates/skillmate-core`。Core、CLI 和 Tauri 同属根目录的 Cargo workspace，共用根 `Cargo.toml`、`Cargo.lock` 和 `target/`。`apps/nsh` 保持独立 workspace 和锁文件：它依赖的 `toml 0.8` 与 Tauri 的 Linux 依赖链对 `toml_datetime` 的精确钉版冲突，无法共用锁文件。修改 NSH 或共享接口后运行 `pnpm check:nsh`、`pnpm test:nsh` 和 `pnpm build:nsh`。NSH CI 覆盖 Rust 桥接、类型检查、无头界面测试和资源构建。

- Node.js 26.x LTS（见 `.nvmrc`）
- pnpm 12.18.0（见 `package.json#packageManager`）
- Rust 1.100.0（见 `rust-toolchain.toml`）
- 当前平台所需的 Tauri v2 系统依赖

先切换到 `.nvmrc` 指定的 Node.js 版本，再安装 Corepack 并启用 pnpm：

```bash
npm install --global corepack@0.36.0
corepack enable pnpm
node --version
corepack --version
pnpm --version
```

使用 fnm 时可运行 `fnm install` 和 `fnm use` 完成项目 Node.js 版本的安装与切换。
Corepack 会按 `package.json#packageManager` 选择 pnpm 版本。

安装依赖：

```bash
pnpm install --frozen-lockfile
```

请使用 `package.json#packageManager` 声明的 pnpm 版本，版本不匹配会直接报错。
pnpm 配置集中在 `pnpm-workspace.yaml`；缓存和 store 使用平台默认目录。
运行脚本前若依赖已过期，会提示错误；先执行 `pnpm install --frozen-lockfile` 再重试，
避免 `pnpm dev` 在启动过程中自动重建依赖目录。
需要镜像时请在个人 `.npmrc` 中配置 `registry`，不要把本机缓存路径提交到仓库。

Windows 的启用与接管依赖目录软链接权限，请先开启开发者模式。应用会在相关预览中检查
链接能力；实际执行时仍会验证目标目录权限。完整 Rust 测试也需要该能力。
Git 测试会创建多个本地仓库；资源紧张时可用 `-- --test-threads=2` 限制测试并行数，
但不要用跳过失败测试代替完整验证。

`apps/tauri/src-tauri/gen/schemas/` 是 Tauri 自动生成的编辑器 schema，不纳入版本控制。
首次运行 `pnpm dev` 或执行 Rust 构建后会生成，无需手工编辑。

## 客户端开发与发布

| 入口 | 开发 | 测试 | 打包 |
| --- | --- | --- | --- |
| `apps/tauri/` | `pnpm dev:tauri` | `pnpm test:tauri` | `pnpm build:tauri` |
| `apps/nsh/` | `pnpm dev:nsh` | `pnpm test:nsh` | `pnpm package:nsh --target macos --sign -` |
| `apps/cli/` | `pnpm dev:cli --help` | `pnpm test:cli` | `pnpm build:cli` |

以上命令在根目录执行。也可在 `apps/tauri` 执行 `pnpm dev`，在 `apps/nsh` 执行 `nsh dev`。`pnpm test` 验证仓库元数据、Core、CLI 和 Tauri。安装指定版本的 NSH CLI 后，运行 `pnpm test:all` 可依次执行 `pnpm test` 和 `pnpm test:nsh`，覆盖全部客户端。共享 Core 变更会触发四套 CI；workflow 语法、发布元数据和脚本测试属于仓库级检查，由 Repo CI 在每次推送和 PR 上运行。

- 两个桌面端共用 `vX.Y.Z` 标签。同步 `apps/tauri/package.json`、`apps/tauri/src-tauri/tauri.conf.json`、同目录的 `Cargo.toml`、根目录 `Cargo.lock` 和 `apps/nsh/nsh.json` 中的应用版本，递增 NSH 的 `build`，并在 `CHANGELOG.md` 添加对应章节。
- 发布前运行 `pnpm test`、`pnpm check:nsh`、`pnpm test:nsh`、`pnpm build:nsh` 和 `TAG_NAME=vX.Y.Z node scripts/release/validate-release.mjs`。推送主分支历史中的版本标签后，[统一发布流程](.github/workflows/tauri-release.yml) 汇总同一提交的两端三平台安装包。全部附件、签名和校验文件就绪后公开同一个 Release。NSH 标注为预览版，`latest.json` 仅供 Tauri 使用。
- NSH 框架升级时同步更新 `apps/nsh/Cargo.toml`、锁文件及 `.github/actions/setup-nsh/action.yml` 的 CLI 版本和三个官方归档的 SHA-256。

## Rust 工程边界

- `crates/skillmate-core` 负责业务规则、存储、路径解析和操作协调。运行 `pnpm rust:test:core` 单独验证。
- `apps/cli` 负责命令解析、输出、退出码和内置 Agent Skill。在该目录运行 `cargo run --locked -- doctor --json`、`cargo test --locked` 或 `cargo build --release --locked`，无需 Node.js 或桌面框架。
- `apps/tauri/src-tauri` 负责桌面命令适配、后台调度和托盘，不依赖 CLI。`smcli` 只在 `apps/cli` 构建，目前没有安装包分发。
- `apps/nsh` 使用独立的 `skillmate-nsh` 数据目录。通过 `pnpm test:nsh` 单独验证。

### 使用 Core 接口

- 需要数据库的操作会在进程内首次使用时完成初始化。`AppState::open()` 用于严格启动，桌面端使用 `AppState::initialize()` 保留受限启动能力。初始化失败会保留到进程退出，修复数据目录后需要重启。只读诊断直接调用 `doctor()`，避免提前执行数据库迁移和事务恢复。
- `list_library_skills()` 返回全部库内容，`get_library_skills()` 只返回尚未分配的内容。
- 安装时用 `preview_install_skill` 生成预览，确认后用同一组选项的 `with_plan` 携带令牌，调用 `try_install_skill`。调用方既要处理 `Err`，也要检查 `InstallResult.success`。`install_skill` 保留桌面端原有的返回格式。
- 对外类型从 `skillmate_core` 根模块导入。新增接口时补充 `crates/skillmate-core/tests/` 下的外部调用测试，涉及真实目录时应隔离用户数据。

## 构建产物清理

Rust 构建产物会持续累积。安装 `cargo-sweep` 后执行：

```bash
cargo install cargo-sweep
pnpm rust:sweep
```

该命令删除根目录 `target` 中超过 14 天未使用的产物，不涉及 NSH 的 `apps/nsh/target`。它不处理
`target/debug/incremental`，该目录的旧增量会话需另行删除；删除后下次构建会重新生成缓存。

## 本地验证

```bash
pnpm test:repo
pnpm frontend:test
pnpm frontend:build
cargo fmt --manifest-path crates/skillmate-core/Cargo.toml -- --check
cargo clippy --manifest-path crates/skillmate-core/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path crates/skillmate-core/Cargo.toml --locked --no-fail-fast
cargo fmt --manifest-path apps/cli/Cargo.toml -- --check
cargo clippy --manifest-path apps/cli/Cargo.toml --all-targets --locked -- -D warnings
pnpm test:cli
cargo fmt --manifest-path apps/tauri/src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path apps/tauri/src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path apps/tauri/src-tauri/Cargo.toml --locked --no-fail-fast
```

## Pull Request 要求

- 说明问题、方案、用户可见变化和验证结果
- 为修复或新增行为补充回归测试
- 不混入无关格式化、重命名或生成文件
- 不提交密钥、凭据、本地数据库、备份仓库或私有文档
- 涉及安装、删除、更新和同步时，明确失败回滚与路径安全策略

提交信息建议使用 Conventional Commits，例如 `fix: restore managed state after failed install`。

## 许可证

提交贡献即表示你有权提交该内容，并同意其按项目的 [GNU AGPL v3 或更高版本](LICENSE)发布。
