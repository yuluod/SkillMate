# SkillMate NSH 预览版

客户端来自 [SkillMate-nsh 的 b49938f](https://github.com/yuluod/SkillMate-nsh/tree/b49938fe32d25feff82588ea96a6f3715661e6ab)。`App.tsx` 和 `src/` 负责 NSH 界面，`src/lib.rs` 将 `skillmate/native` 映射到 [共享 Core](../../crates/skillmate-core/src/lib.rs)。安装预览、计划校验、事务和恢复都由 Core 处理。

## 开发和构建

安装仓库指定的 Rust 工具链和 [NSH CLI 0.10.0](https://github.com/longbridge/nsh/releases/tag/v0.10.0)。在仓库根目录运行 `pnpm exec nsh --version`，确认版本与 `apps/nsh/Cargo.lock` 中的 `nsh-core` 一致。

| 命令 | 用途 |
| --- | --- |
| `pnpm dev:nsh` | 启动本机开发窗口 |
| `pnpm check:nsh` | 检查 Rust 与 TSX 类型 |
| `pnpm test:nsh` | 执行 Rust 测试和 NSH 无头界面测试 |
| `pnpm build:nsh` | 构建应用资源 |
| `pnpm package:nsh --target macos --sign -` | 使用临时签名打包 macOS 应用，产物在 `apps/nsh/.nsh/out/` |
| `pnpm package:nsh --target windows` 或 `pnpm package:nsh --target linux` | 在对应系统上打包 Windows 或 Linux 应用 |

也可在本目录直接执行 `nsh check`、`nsh test`、`nsh build`、`nsh package --target macos --sign -`。首次运行需要联网取得工具和依赖。只验证 Rust 时运行 `cargo test --locked`，其中真实桥接测试使用 Unix 子进程的临时目录。`.nsh/` 与 `target/` 是本地生成物。

## 数据与发布

预览版使用独立应用标识。系统应用数据目录下的 `skillmate-nsh/` 保存数据库、配置、技能集和恢复日志，默认库在 `skillmate-nsh/skills`，可用 `SKILLMATE_NSH_LIBRARY_DIR` 指定绝对路径。Tauri 和 CLI 仍用 `skillmate/` 与 `SKILLMATE_LIBRARY_DIR`。原 NSH 仓库该版本的源码也使用 `skillmate/`，本次不会自动迁移旧库或接管旧连接。

两端能看到同一批助手目录，共用 `skillmate/operations.lock`，各自记录管理状态和撤销内容。请为两个客户端选择不同的统一库，并用创建连接的客户端管理该连接。预览版不连接原仓库的自动更新源，也不参与主仓 Tauri 发版。

`nsh.json` 的 `version` 与 Tauri 应用版本一致，独立于 NSH 框架版本。推送 `vX.Y.Z` 标签时，[统一发布流程](../../.github/workflows/tauri-release.yml) 调用 [NSH 打包流程](../../.github/workflows/nsh-release.yml)。在同一个 Release 中选择 `SkillMate-NSH-` 开头的预览版安装包。自动更新仅供 Tauri 使用。
