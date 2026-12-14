# 参与贡献

感谢你改进 SkillMate。提交改动前，请先确认问题范围明确，并尽量保持 diff 小而完整。

## 开发环境

默认使用 Tauri。开发 [NSH 客户端](apps/nsh/README.md) 另需 NSH CLI 0.9.0。两个客户端通过 Cargo 路径依赖复用 `crates/skillmate-core`，各自维护锁文件。Core 的依赖变化时也要检查 `apps/nsh/Cargo.lock`。修改 NSH 或共享接口后运行 `pnpm check:nsh`、`pnpm test:nsh` 和 `pnpm build:nsh`。主仓 CI 的 NSH 任务只覆盖 Rust 桥接。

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

`src-tauri/gen/schemas/` 是 Tauri 自动生成的编辑器 schema，不纳入版本控制。
首次运行 `pnpm dev` 或执行 Rust 构建后会生成，无需手工编辑。

## Rust 工程边界

`crates/skillmate-core` 负责业务规则、存储、操作协调和 CLI 命令逻辑，可独立测试，无需 Tauri。
`src-tauri` 通过本地路径依赖调用 Core，负责桌面命令适配、后台调度、托盘和桌面及 CLI 的二进制入口。
两者分别维护 `Cargo.lock`。在仓库根目录运行 `pnpm dev` 开发桌面应用，`pnpm build` 打包，
`pnpm rust:test` 验证两个 Rust 工程，`pnpm rust:test:core` 单独验证业务逻辑。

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

该命令删除 `src-tauri/target` 中超过 14 天未使用的产物。它不处理
`target/debug/incremental`，该目录的旧增量会话需另行删除；删除后下次构建会重新生成缓存。

## 本地验证

```bash
pnpm frontend:test
pnpm frontend:build
cargo fmt --manifest-path crates/skillmate-core/Cargo.toml -- --check
cargo clippy --manifest-path crates/skillmate-core/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path crates/skillmate-core/Cargo.toml --locked --no-fail-fast
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked --no-fail-fast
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
