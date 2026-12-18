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
  <a href="README.md">简体中文</a> · English
</p>

# SkillMate

[Download installers](https://github.com/yuluod/SkillMate/releases/latest) · Starting with 0.3.0, choose **SkillMate-Tauri** for the stable desktop app and upgrades, or **SkillMate-NSH** for the native preview. Keep their library roots separate.

SkillMate is a cross-platform **AI Skills manager** for inventorying, adding, adopting, enabling, and maintaining directory-based Skills used by different AI coding tools.

It does not try to replace each agent's own plugin system. Instead, it solves a more fundamental problem: where a Skill came from, who manages it, which platforms and projects use it, and how to avoid content drift caused by duplicated copies.

## At a glance

- Keep one library master copy and explicitly enable it per platform or project.
- Inventory external Skills, identify duplicates and drift, and adopt or ignore entries.
- Create Skills from a template and check their structure and static risks.
- Check updates manually or on a schedule, preview and confirm changes, and roll back using snapshots.
- Organize and migrate setups with tags, scenarios, manifests, and Git backup.

## Why SkillMate

Claude Code, Codex, Gemini CLI, Cursor, and other tools use different global and project directories. Manually copying the same Skill between them quickly creates problems:

- You cannot easily tell which copy a project is actually loading.
- Project-level and global Skills with the same name may shadow each other.
- Multiple copies of the same capability gradually diverge.
- Responsibility for updates from Git, external CLIs, and local directories becomes unclear.
- Reproducing the same setup on another computer or project is difficult.

SkillMate organizes these files around one managed master copy and explicit enablement links, while keeping externally installed content visible.

It does not compete with `npx skills`: installation can stay with the skills CLI, while SkillMate identifies that content and shows its ownership and deployment locations. Links pointing to primary copies in `.agents/skills` are marked as managed by an external installer. Physical copies there are recognized too when the project contains `skills-lock.json` or a platform discovery directory in the same scope contains a link to the primary copy. Global detection includes platform compatibility directories; project detection uses only project directory conventions. Updates still use the original command.

## Core model

SkillMate divides the Skill lifecycle into explicit operations:

- **Add**: resolve content from Git, a local directory, or Claude Marketplace and copy it into the SkillMate library without selecting a platform or project.
- **Adopt**: move an existing physical Skill from an agent directory into the library, then replace its original location with a managed directory link.
- **Enable**: create a directory link from the library to a platform's global or project directory.
- **Disable**: remove an enablement link while keeping the master copy in the library.
- **Delete**: remove a master copy managed by SkillMate. Normal deletion first moves it to SkillMate's own trash and provides a 120-second undo window that survives an app restart.

```mermaid
flowchart TB
    source["Git · Local directory · Marketplace"] -->|Add| library
    template["Name and description"] -->|Create from template| library
    external["Existing external physical Skill"] -->|Preview and confirm adoption| library
    library[("SkillMate library<br/>Content · Provenance · Update state")]
    library -->|Enable globally| global["Agent global directory<br/>Managed directory link"]
    library -->|Enable for a project| project["Project Skill directory<br/>Managed directory link"]
    library -. Replace original location after adoption .-> original["Original location<br/>Managed directory link"]
```

Arrows show operations; each enabled location links back to the library master copy. Ignoring only hides an external entry: it neither moves files nor changes ownership.

The library owns content, provenance, and update state. Agent directories only describe where a Skill is enabled. SkillMate never adopts or overwrites external content automatically; adoption must be explicitly requested and confirmed from a write plan.

## Supported platforms and directories

| Platform | Default global enablement directory | Additional discovery directories | Project directory |
| --- | --- | --- | --- |
| Claude Code | `~/.claude/skills` | — | `.claude/skills` |
| Codex | `~/.agents/skills` | `~/.codex/skills` | `.agents/skills` |
| OpenClaw | `~/.openclaw/skills` | `~/.agents/skills` | `skills` |
| Gemini CLI | `~/.gemini/skills` | `~/.agents/skills` | `.gemini/skills` |
| Cursor | `~/.cursor/skills` | — | `.cursor/skills` |
| OpenCode | `~/.config/opencode/skills` | — | `.opencode/skills` |
| GitHub Copilot | `~/.copilot/skills` | — | `.github/skills` |
| Devin | `~/.config/devin/skills` | `~/.codeium/windsurf/skills`, `~/.codeium/windsurf-next/skills`, `~/.codeium/windsurf-insiders/skills`, `~/.agents/skills` | `.devin/skills` |
| DeepSeek Harness | `~/.dsh/skills` | `~/.agents/skills` | `.dsh/skills` |
| ZCode | `~/.zcode/skills` | `~/.agents/skills` | `.zcode/skills` |
| Kimi Code | `~/.kimi-code/skills` | `~/.agents/skills` | `.kimi-code/skills` |

SkillMate scans every discovery directory declared for a platform. Project inspection merges project-level and global content, applies project-first precedence, and shows inferred visible Skills and the number shadowed by a same-named project Skill. This is inferred from directory conventions; it does not verify what an Agent has loaded at runtime. For Cursor, Gemini CLI, GitHub Copilot, OpenCode, and Kimi Code, project inspection additionally scans the shared `.agents/skills` directory (the upstream Agent Skills convention); enablement still writes to the project directory listed in the table.

On Windows, SkillMate prefers directory symbolic links, which require Developer Mode or symbolic-link creation privileges for the SkillMate process. Enable and adoption previews probe directory symlink support in an isolated temporary directory; when symlinks are unavailable, SkillMate probes NTFS junction as a fallback (no privilege required, but the deployment location and the library must both sit on a local volume — no network paths — and some tools traverse junctions as their target). When neither mechanism works, `directory_symlink_unavailable` blocks the operation without changing existing Skill content; junction fallback is explicitly marked in preview actions. Successful checks are cached for 30 seconds and failures for 2 seconds. After fixing permissions, wait briefly and preview again; if it still fails, check access to the system temporary directory. The probe does not validate the actual deployment directory's filesystem or permissions: applying still creates the real link and rolls back on failure. Adding a Skill to the library alone does not require this privilege.

## Source, manager, and update responsibility

Content source, current manager, and update mechanism are separate concepts in SkillMate:

| Scenario | Content source | Manager | Update mechanism |
| --- | --- | --- | --- |
| Git Skill added by SkillMate | GitHub / Git | SkillMate | Checked and updated by SkillMate |
| Local Skill added by SkillMate | Local directory | SkillMate | Maintained manually |
| Skill installed by `npx skills` | External CLI | skills CLI | Updated with `npx skills update` |
| Skill installed by npm, pip, or another CLI | External CLI | Original installer | Updated with the original installer |
| Skill placed by an agent, plugin, or user | Git / local / unknown | External or manual | External tool or manual maintenance |
| Skill explicitly adopted by the user | Original source retained | SkillMate | Depends on whether the source can be reconstructed |

Discovering a directory does not make SkillMate its owner. Only content added to the library and registered by SkillMate is considered managed.

## Features

### Inventory and project inspection

Choose a project folder from Overview, Deployments, or Scenarios. Successful inspections enter the recent project list; pin frequently used projects for quick access. Records stay on this device, and removing a record never deletes project files. Enabling a Skill or scenario prefills the selected project, while agents and global/project scope remain selectable before confirmation.

- Scan global Skill directories for every supported platform.
- Inspect a project path and calculate the Skills visible to each platform.
- Distinguish project, global, shadowed, and shared discovery entries.
- The Skill library lists each logical Skill once: deployments across platforms merge into one row, and the detail pane disables them per location.
- Search and sort inside the library list, with All, Not enabled, Updates, and Needs attention filters. Desktop shows the first visible Skill’s details by default; smaller screens switch to details after selecting a row.
- External entries you never want SkillMate to manage can be ignored: the entry is hidden via a local record and can be restored from the Ignored view at any time. Overview counts, duplicate reminders, and content-drift reminders also follow the ignore set. Groups are reclassified using the remaining copies after some are ignored; fewer than two copies produce no reminder. Ignoring never deletes files, never changes registrations, and scans still run in full; managed content cannot be ignored, and ignore records are never carried in exports.
- Search matches the `SKILL.md` body in addition to name and description: the primary copy is read live and each hit shows a file:line excerpt; above 1,000 entries body search is disabled with a notice, falling back to name and description only.
- Choose “Enable to…” in the library to select agents and global/project scope in the right pane, then preview and confirm the file plan. Returning to details does not enable the Skill.
- Show externally managed counts and missing sources on Overview.
- Display content source, manager, update mechanism, and enabled platforms.
- Summarize structure issues, static risks, local changes, content drift, and scan diagnostics.
- Detect same-named Skills scattered across platform directories: identical-content groups suggest adopting one copy and enabling it everywhere, while differing-content groups offer the cross-platform sync entry. Grouping relies only on name and content fingerprint, never on platform inference, and SkillMate never merges or deletes copies automatically.

### Structure and safety checks

- Detect the exact, case-sensitive `SKILL.md` filename required by the Agent Skills specification.
- Validate YAML frontmatter, required `name` and `description` fields, name format, and directory-name consistency.
- Read optional fields such as `compatibility`, `license`, `metadata`, and `allowed-tools`.
- Recognize resource directories such as `references/`, `scripts/`, and `assets/`.
- Inspect scripts, dependency manifests, symbolic links, hidden files, network access, and environment-variable references.
- Run a low-confidence prompt-injection heuristic over the `SKILL.md` body (excluding frontmatter): instruction overrides, possible data exfiltration, requests to disable safety checks, and possible encoded payloads.
- Classify structures as `Conformant`, `Needs attention`, or `Not a Skill`.

Static checks are used only for previews and installation decisions. The injection heuristic is advisory and never enters the blocking policy list; install and update previews list each matched line, and a line can be marked as reviewed once confirmed harmless. Review state is registered by content fingerprint, so the same wording prompts only once across any Skill, and a content change prompts again. SkillMate never executes scripts inside a Skill or runs third-party installation commands to infer provenance.

### Add sources

#### Git repositories

SkillMate accepts regular repository URLs, GitHub shorthand, GitHub tree URLs, and the `#ref:path` subdirectory syntax:

```text
https://github.com/example/skills.git
example/skills
https://github.com/example/skills.git#main:skills/writer
https://github.com/example/skills/tree/main/skills/writer
```

Git previews use a temporary clone. The added copy excludes `.git`, `.hg`, and `.svn`, while repository, ref, subdirectory, and installed commit metadata are stored separately for later update checks.

If a repository contains multiple Skills, you must explicitly select the directories to add.

#### Local directories

A directory containing one Skill can be added directly. A directory containing multiple Skills also requires an explicit selection, and SkillMate copies only the selected entries.

#### Claude Marketplace

The advanced source selector accepts:

```text
plugin
plugin@marketplace
```

SkillMate reads the local Claude Marketplace manifest, resolves a plugin to a local directory or Git source, and passes it through the same structure preview, risk checks, and write plan. Marketplace plugins sourced from npm are explicitly delegated to their original installer; SkillMate does not execute npm installation.

The [skills.sh](https://skills.sh/) catalog and GitHub Repository Search are discovery channels only. Adding a result still goes through the complete inspection flow. A result shows "Added" when the unified library already holds a managed registration from the same Git source (including origins preserved by adoption): GitHub results match at repository granularity, while skills.sh results also compare the skill subdirectory; external read-only entries found by scanning do not count as added.

### Adopt external Skills

External physical directories found during scanning remain read-only by default. The adoption flow:

1. Verifies the owning platform and global or project scope.
2. Builds a provenance, structure, safety-policy, and file-action preview.
3. Copies the content into the library.
4. Replaces the original physical directory with a managed link to the master copy.
5. Migrates provenance and update state.

Nested Skills from Git repositories retain their path relative to the repository root, so later updates do not accidentally target the whole repository. Saved scenarios referencing the original path are migrated to the library original. If any step fails, SkillMate attempts to restore the original directory, scenario references, and registration data.

### Make an independent project copy (optional)

Enablement still creates a directory link to the library by default; Skills are never automatically copied into a project. To commit Skill files alongside a project, enter its path in the project inspector on Enablement locations, expand the relevant Agent, and select “Make project copy” next to a managed project link. Review the plan and confirm the conversion.

Only the selected project link is replaced. The library original and other deployments remain intact. The physical copy is released from management at that location, retaining provenance and tags. The project maintains it independently, without following library updates; scanning never adopts it automatically. External links, global links, and existing physical directories cannot be converted through this action.

Conversion reuses structure validation, safety policy, and transaction recovery. Internal links, incomplete safety scans, or content changes after preview block the operation. A copy or registration failure restores the original link and managed state.

### Library location

The default library is stored under the system application-data directory at `skillmate/skills`. You can change it in Settings or use an environment variable:

```text
SKILLMATE_LIBRARY_DIR=/absolute/path/to/skills
```

The following constraints protect existing installations:

- The path must be absolute.
- The library can move only when both the current and destination directories are empty.
- It cannot be placed inside any agent's global Skill discovery directory.
- Settings become read-only while the environment variable is active.

These rules prevent existing enablement links from breaking and ensure that adding a Skill never implicitly enables it globally.

The library page offers “New Skill”: enter a name and description to generate a spec-compliant `SKILL.md` skeleton directly into the library. The same structure validation (name format, directory-name consistency, required description) runs live while typing, so invalid input never leaves a half-created directory; once created you can “Enable to…” immediately. The template is a static skeleton only — no model-generated content.

### Skill updates

- Git Skills managed by SkillMate can be checked and updated when their source is reconstructable.
- Optional scheduled checks (Settings → Application updates; off by default, daily or weekly): while the app is running, due checks silently use the same batch engine as manual checks across the full checkable inventory, regardless of search, tag, or scenario filters. They refresh update status and the “Updates” count without installing updates automatically. Checks reach each Skill’s upstream Git remote; failures keep the last results silently.
- Repository subdirectories and pinned refs are retained in provenance metadata.
- Local sources are checked only for availability; SkillMate does not update them automatically.
- `legacy_npm` and `legacy_pip` identify historical sources and direct users to the original updater.
- External content remains visible but is maintained by its installer or the user.

Choose **Preview update** to review installed and upstream commits, registered deployment locations, and added, removed, or modified files with their before/after content. Connected library links receive the update; independent project copies are unaffected. Unregistered external links are not listed. Repair or disable disconnected managed locations before previewing again.

The diff lists up to 200 files and displays UTF-8 text up to 8 KiB per file, with a 64 KiB text budget per side. Binary, large, and over-budget content is marked as omitted; plan validation still uses full content fingerprints. Scanning stops with an error above 10,000 files, 256 MiB of content, or 32 directory levels.

Safety policy is evaluated again before an update. Changes to local content, upstream commits, deployment relationships, or policy invalidate the preview token. Applying first downloads and validates one snapshot while the existing library original and deployment links remain readable, then replaces content through local file operations. Existing transaction recovery covers library files, provenance, and related deployment state together, attempting to restore them together on failure.

After a successful update, the replaced version is kept as an update snapshot (up to the last 2 versions per Skill). The detail pane shows “Rollback available” with the source version and lets you preview and confirm a rollback to the previous version. Rollback follows the same preview → plan-token → transaction path: it lists the files to restore and affected deployment locations, managed deployments follow the rollback, and independent project copies are untouched. The displaced current version is also kept as a snapshot, so rollback is itself reversible (rolling back again moves forward). Rollback is subject to the current install policy and structure rules — a snapshot that no longer complies is rejected. Startup cleanup bounds the snapshot store; when a snapshot cannot be preserved (for example an unwritable snapshot store), SkillMate gives up keeping it with a notice in the result — the update itself is unaffected and no other operation is blocked.

```mermaid
flowchart TB
    check["Manual check / Scheduled check while app runs"] --> available["Update available"]
    available --> preview["Preview changes and affected locations"]
    preview -->|Confirm and validate| update["Update the library master copy"]
    update --> current["New version active<br/>Managed deployments follow"]
    update --> snapshot[("Keep previous-version snapshots<br/>Up to 2 per Skill")]
    snapshot --> rollback["Preview rollback and evaluate current policy"]
    rollback -->|Confirm| restore["Restore the previous version<br/>Keep displaced version as a snapshot"]
```

Checks only refresh update status; updates and rollbacks require user confirmation. Snapshot preservation failures are reported explicitly, so rollback is not guaranteed for that update.

### Application updates

SkillMate checks, verifies, and installs application updates through GitHub Releases and the Tauri updater. Automatic startup checks can be configured in Settings. When a new release is found, it can be installed directly from the notification or ignored for the current prompt.

### Organization, scenarios, and migration

- **Tags**: tag and filter Skills; create, rename, recolor, and delete tags.
- **Scenarios**: save groups of Skills for writing, development, review, or other tasks, inspect missing entries, and reuse the group.
- **Scenario enablement**: **View collection** filters the inventory; **Enable scenario** opens a batch preview. Every entry must exist in the library; add missing Skills or explicitly adopt external content first.
- **Bulk enablement**: select library Skills or enable a saved scenario, choose agents and global/project scope, then confirm the write plan. Existing managed links to the same library original are retained, and missing deployments are added without disabling other Skills. Each target runs its own transaction; partial failures report completed and failed items and can be retried after a new preview.
- **Import / export**: export tags, scenarios, and the managed Skill inventory, with a change preview before import.
- **Git backup**: snapshot explicitly managed content into a local Git repository and optionally push it to a remote.
- **SkillMate manifest**: use `skillmate.toml` to reconcile a target state through `install`, `keep`, and `remove` actions.
- **Environment snapshots**: save a set of Skill sources, preview and apply it, and perform a one-time rollback.

A project-managed Skill can be exported to `skillmate.toml` in the project root. The manifest records source, target platform, pinned ref, and content hash. Reapplying it reconciles only that project and does not affect global or unrelated projects.

## Command line

[smcli](apps/cli/) builds independently under `apps/cli`, uses the same `skillmate` data directory as the desktop app by default, and is not distributed with the Tauri installer. The NSH preview uses its own `skillmate-nsh` data directory.

Run `cargo install --locked --path apps/cli` from the repository root to install the command in Cargo’s binary directory. CLI development requires no Node.js, Tauri, or NSH installation. To preview the commands, run `cargo run --locked --manifest-path apps/cli/Cargo.toml -- --help`.

```text
smcli scan [--json]
smcli list [--json]
smcli project <project-directory> [--json]
smcli doctor [--json]
smcli add <source> [--source git|local|claude_marketplace] [--skill <relative-path>]... [--plan-token <token>] [--json]
smcli enable <library-skill-directory> --assistant <Agent> [--project <project-directory>] [--plan-token <token>] [--json]
smcli adopt <skill-directory> --assistant <Agent> [--project <project-directory>] [--plan-token <token>] [--json]
smcli maintain [--json]
smcli library [--set <absolute-path>] [--json]
smcli agent-skill [--install <skills-root>]
smcli plan <skillmate.toml> [--json]
smcli verify <skillmate.toml> [--json]
smcli apply <skillmate.toml> --plan-token <token> [--json]
```

`add`, `enable`, and `adopt` use a two-phase write flow. The first invocation produces a plan; after confirmation, repeat the same command with the emitted `plan-token`. Declarative operations run `plan` first and pass its token to `apply`. A change to the source, target, policy, or current state invalidates an older token.

Examples:

```bash
# Preview the operation
smcli add example/skills --skill skills/writer

# Repeat the same arguments with the confirmed token
smcli add example/skills --skill skills/writer --plan-token <token>

# Inspect the Skills that are effective for each agent in a project
smcli project /path/to/project

# Enable a library Skill in a Codex project
smcli enable /path/to/library/writer --assistant Codex --project /path/to/project
```

`agent-skill --install` installs the bundled SkillMate Agent Skill into a specified Skills root. If the destination already exists, including as a broken symbolic link, the command refuses to overwrite it.

`doctor` is a read-only health check built on the same scan data as the app overview. It reports categorized findings — broken deployment links, missing origins, nonstandard structure, local drift, externally managed entries, and directory link capability — each with a suggested action. Exit code `0` means healthy, `1` warnings, `2` errors, which suits CI gates and scripting.

## Reliability and data boundaries

- Compensating transactions coordinate filesystem changes, SQLite, and sidecar state; failures trigger rollback and report incomplete recovery steps.
- Write operations use plan tokens bound to source, target, and current state to prevent stale plans from executing.
- SkillMate automatically modifies only content explicitly registered as managed.
- Existing external destinations block enablement and are never silently overwritten.
- Destructive operations are blocked or require a fresh confirmation after local changes to managed content.
- Normal deletion uses SkillMate's own trash, and restoration never overwrites new content at the original path.
- Windows, macOS, and Linux use platform-appropriate safe path and directory-link handling.

Git backup stores managed Skill content, not a full application backup. Snapshots exclude the database, tags, scenarios, environment snapshots, sidecars, runtime caches, and directory links, as well as common credential and secret files.

To ensure the committed bytes match the security scan, Git backup commits the verified Git tree directly. Git clean filters still apply, but commit hooks are not executed and `commit.gpgSign` is not applied automatically.

## Current scope

SkillMate currently focuses on directory-based Agent Skills and does not provide:

- Full extension management for VS Code, Cursor, Windsurf, Zed, or similar editors.
- Third-party npm or PyPI installation entry points.
- MCP configuration or server management.
- A team-private registry or account synchronization.
- Model-driven automatic installation decisions.

Natural-language or complex inputs that cannot be classified by local rules may be shown as eligible for model-assisted detection, but the current release does not call a model API automatically.

## Local development

Tauri remains the default desktop client. The [NSH preview](apps/nsh/README.md) uses the same Rust core. Install NSH CLI 0.10.0 and run `pnpm dev:nsh`. The preview stores its data in `skillmate-nsh`. Both clients access the same assistant directories. Keep their library roots separate.

The clients in `apps/tauri/` and `apps/nsh/` share `crates/skillmate-core/`. Root commands `pnpm dev` and `pnpm build` default to Tauri. Use `pnpm test:tauri` and `pnpm test:nsh` to test each client independently. One `vX.Y.Z` tag publishes both clients in the same release. Automatic updates apply only to Tauri.

You need Node.js 26.x LTS, pnpm 12.18.0, Rust, and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your operating system.
See the [development environment guide](CONTRIBUTING.md#开发环境) for Node.js, Corepack, and pnpm setup.

```bash
pnpm install --frozen-lockfile
pnpm dev
```

Tests and production build:

```bash
pnpm test
pnpm build
```

## Downloads and project information

- [Download releases](https://github.com/yuluod/SkillMate/releases)
- [GNU AGPL v3 or later](LICENSE)
- [Security policy](SECURITY.md)
- [Contributing](CONTRIBUTING.md)
