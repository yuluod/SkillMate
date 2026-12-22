import React from "react";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App.jsx";
import { I18nProvider } from "../lib/i18n.jsx";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}), emit: vi.fn() }));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: vi.fn(async () => "0.0.17") }));
vi.mock("@tauri-apps/plugin-updater", () => ({ check: vi.fn(async () => null) }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }));

const healthy = {
  name: "healthy", path: "/tmp/skillmate/healthy", tags: [], size: "1 KB",
  source_type: "git", origin_kind: "git", managed_by_app: true,
  structure_status: "complete", structure_warnings: [],
  can_check: true, can_sync: false, has_update: false, sync_state: "current",
};
const risky = {
  ...healthy, name: "risky", path: "/tmp/skillmate/risky",
  structure_status: "nonstandard", structure_warnings: ["missing_entry_document"],
  can_sync: true, has_update: true, sync_state: "behind",
};

function start(skills = [healthy, risky], checkedState = "behind", assistants = []) {
  invoke.mockImplementation(async (command, args) => {
    if (command === "dashboard_inventory") return [assistants, skills];
    if (["get_all_tags", "get_scenarios", "list_trashed_skills", "list_ignored_skills"].includes(command)) return [];
    if (command === "get_git_backup") return { enabled: false, repo_path: "", remote_url: "" };
    if (command === "get_library_settings") return { path: "/tmp/skillmate", configurable: true };
    if (command === "get_install_policy") return { mode: "warn" };
    if (command === "check_updates") return args.paths.map(path => ({
      path, syncState: checkedState, hasUpdate: checkedState === "behind",
      canCheck: true, canSync: checkedState === "behind",
    }));
    throw new Error(`测试未配置命令：${command}`);
  });
  return render(<I18nProvider><App /></I18nProvider>);
}

beforeEach(() => {
  window.history.replaceState({}, "", "/#/skills");
  localStorage.clear();
  localStorage.setItem("skillmate-language", "zh-CN");
  localStorage.setItem("skillmate-auto-check-updates", "false");
  vi.stubGlobal("matchMedia", vi.fn(() => ({
    matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn(),
  })));
  invoke.mockReset();
});
afterEach(() => vi.unstubAllGlobals());

describe("技能库与父页面协作", () => {
  it("列表内搜索筛选详情，启用在侧栏打开并可无写入返回", async () => {
    const user = userEvent.setup();
    start([healthy, { ...risky, manifest_description: "分析项目安全问题" }]);
    await screen.findByText("healthy", { selector: ".skill-title" });
    expect(screen.getByRole("complementary", { name: "healthy 详情" })).toBeTruthy();
    const search = screen.getByRole("searchbox", { name: "搜索技能" });
    expect(search.closest(".skills-main")).toBeTruthy();
    await user.click(within(screen.getByRole("navigation")).getByRole("button", { name: "概览" }));
    await user.keyboard("{Control>}k{/Control}");
    expect(document.activeElement).toBe(screen.getByRole("searchbox", { name: "搜索技能" }));
    await user.type(screen.getByRole("searchbox", { name: "搜索技能" }), "安全问题");
    await screen.findByRole("complementary", { name: "risky 详情" });
    expect(screen.queryByText("healthy", { selector: ".skill-title" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "启用 risky" }));
    expect(screen.getByRole("complementary", { name: "启用 Skill" })).toBeTruthy();
    expect(screen.queryByRole("dialog")).toBeNull();
    await user.click(screen.getByRole("button", { name: "返回技能详情" }));
    expect(screen.getByRole("complementary", { name: "risky 详情" })).toBeTruthy();
    expect(invoke.mock.calls.some(([command]) => ["preview_install_skill", "install_skill"].includes(command))).toBe(false);
  });

  it("概览待办入口保留需处理筛选，统计块显示全部技能", async () => {
    const user = userEvent.setup();
    start();
    await screen.findByText("healthy", { selector: ".skill-title" });
    const navigation = within(screen.getByRole("navigation"));
    await user.click(navigation.getByRole("button", { name: "概览" }));
    expect(screen.queryByLabelText("开始工作")).toBeNull();
    await user.click(screen.getByRole("button", { name: /有 1 个结构问题/ }));
    expect(screen.queryByText("healthy")).toBeNull();
    expect(screen.getByText("risky", { selector: ".skill-title" })).toBeTruthy();
    await user.click(navigation.getByRole("button", { name: "概览" }));
    await user.click(within(screen.getByLabelText("本机 Skill 状态摘要")).getByRole("button", { name: /库中 Skills/ }));
    expect(await screen.findByText("healthy", { selector: ".skill-title" })).toBeTruthy();
  });

  it("状态筛选后的全选与取消只修改可见条目", async () => {
    const user = userEvent.setup();
    start();
    await screen.findByText("healthy", { selector: ".skill-title" });
    await user.click(screen.getByRole("button", { name: /需处理/ }));
    await user.click(screen.getByRole("button", { name: "选择当前结果" }));
    expect(screen.getByText("已选择 1 个 Skill")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "取消选择当前结果" }));
    expect(screen.queryByRole("region", { name: "批量操作" })).toBeNull();
    await user.click(screen.getByRole("button", { name: /全部/ }));
    expect(screen.getByRole("checkbox", { name: "选择 healthy" }).checked).toBe(false);
    expect(screen.getByRole("checkbox", { name: "选择 risky" }).checked).toBe(false);
  });

  it("外部来源有更新时保留说明但不显示受管更新按钮", async () => {
    const user = userEvent.setup();
    start([{ ...risky, managed_by_app: false, can_sync: false, update_strategy: "external_cli" }]);
    const row = (await screen.findByText("risky", { selector: ".skill-title" })).closest('[role="row"]');
    expect(within(row).queryByRole("button", { name: "更新" })).toBeNull();
    await user.click(row);
    const pane = screen.getByRole("complementary", { name: "risky 详情" });
    expect(within(pane).getByText("发现更新，请通过原安装器更新")).toBeTruthy();
    expect(within(pane).queryByRole("button", { name: "更新" })).toBeNull();
  });

  it("检查更新后技能库筛选和详情立即显示实时结果", async () => {
    const user = userEvent.setup();
    start([healthy]);
    await screen.findByText("healthy", { selector: ".skill-title" });
    await user.click(within(document.querySelector(".surface-header")).getByRole("button", { name: "检查更新" }));
    await screen.findByText("全部检查完成");
    await user.click(within(screen.getByRole("main")).getByRole("button", { name: /^可更新\s*1$/ }));
    const row = screen.getByText("healthy", { selector: ".skill-title" }).closest('[role="row"]');
    expect(within(row).getByRole("button", { name: "更新" })).toBeTruthy();
    await user.click(row);
    expect(screen.getByText("发现更新，可由 SkillMate 安装")).toBeTruthy();
    expect(invoke.mock.calls.filter(([command]) => command === "dashboard_inventory")).toHaveLength(1);
  });

  it.each([
    ["current", "已是最新，可随时重新检查"],
    ["failed", "上次检查失败，可以重新检查"],
  ])("检查变为 %s 后清除旧更新提示并刷新详情", async (state, summary) => {
    const user = userEvent.setup();
    start([risky], state);
    await screen.findByText("risky", { selector: ".skill-title" });
    await user.click(within(document.querySelector(".surface-header")).getByRole("button", { name: "检查更新" }));
    await screen.findByText(state === "failed" ? "检查完成，1 个 Skill 未能确认更新状态" : "全部检查完成");
    const main = within(screen.getByRole("main"));
    expect(main.getByRole("button", { name: /^可更新\s*0$/ })).toBeTruthy();
    expect(main.queryByRole("button", { name: "更新" })).toBeNull();
    await user.click(screen.getByText("risky", { selector: ".skill-title" }).closest('[role="row"]'));
    expect(screen.getByText(summary)).toBeTruthy();
  });

  it("详情栏可以直接停用受管链接", async () => {
    const user = userEvent.setup();
    start([{ ...healthy, source_type: "symlink" }]);
    const row = (await screen.findByText("healthy", { selector: ".skill-title" })).closest('[role="row"]');
    await user.click(row);
    const pane = screen.getByRole("complementary", { name: "healthy 详情" });
    expect(within(pane).getByRole("button", { name: "停用 healthy" })).toBeTruthy();
  });

  it("外部条目可忽略并在已忽略视图撤销，文件与登记不受影响", async () => {
    const user = userEvent.setup();
    const external = {
      ...healthy, name: "manual", path: "/tmp/manual/manual", managed_by_app: false,
      source_type: "local", origin_kind: "local", sync_state: "unprobed", can_check: false,
    };
    let ignored = [];
    invoke.mockImplementation(async (command, args) => {
      if (command === "dashboard_inventory") return [[], [external, healthy]];
      if (command === "list_ignored_skills") return ignored;
      if (command === "set_skill_ignore") {
        if (args.ignored) ignored = [...ignored, args.skillPath];
        else ignored = ignored.filter((path) => path !== args.skillPath);
        return args.ignored ? "已忽略" : "已取消忽略";
      }
      if (["get_all_tags", "get_scenarios", "list_trashed_skills"].includes(command)) return [];
      if (command === "get_git_backup") return { enabled: false, repo_path: "", remote_url: "" };
      if (command === "get_library_settings") return { path: "/tmp/skillmate", configurable: true };
      if (command === "get_install_policy") return { mode: "warn" };
      throw new Error(`测试未配置命令：${command}`);
    });
    render(<I18nProvider><App /></I18nProvider>);
    await screen.findByText("manual", { selector: ".skill-title" });

    const row = screen.getByText("manual", { selector: ".skill-title" }).closest('[role="row"]');
    await user.click(within(row).getByRole("button", { name: "manual 的更多操作" }));
    await user.click(screen.getByRole("button", { name: "忽略此条目" }));

    await screen.findByRole("button", { name: /^已忽略\s*1$/ });
    expect(screen.queryByText("manual", { selector: ".skill-title" })).toBeNull();
    const ignoreCalls = invoke.mock.calls.filter(([command]) => command === "set_skill_ignore");
    expect(ignoreCalls).toHaveLength(1);
    expect(ignoreCalls[0][1]).toEqual({ skillPath: "/tmp/manual/manual", ignored: true });
    expect(invoke.mock.calls.some(([command]) => ["delete_skill", "trash_skill"].includes(command))).toBe(false);

    await user.click(screen.getByRole("button", { name: /^已忽略\s*1$/ }));
    const ignoredRow = screen.getByText("manual", { selector: ".skill-title" }).closest('[role="row"]');
    await user.click(within(ignoredRow).getByRole("button", { name: "manual 的更多操作" }));
    await user.click(screen.getByRole("button", { name: "取消忽略" }));

    await screen.findByText("manual", { selector: ".skill-title" });
    expect(screen.queryByRole("button", { name: /^已忽略/ })).toBeNull();
    expect(invoke.mock.calls.filter(([command]) => command === "dashboard_inventory")).toHaveLength(1);
  });

  it("未启用筛选只显示没有启用位置的库内 Skill", async () => {
    const user = userEvent.setup();
    start([healthy], "current", [
      {
        name: "Claude Code", icon: "claude", exists: true, path: "/tmp/.claude/skills", paths: [], diagnostics: [],
        skills: [{
          ...healthy, name: "deployed", path: "/tmp/.claude/skills/deployed", ai: "Claude Code", aiIcon: "claude",
          source_type: "deployment", symlink_source: "/tmp/skillmate/deployed",
        }],
      },
    ]);
    await screen.findAllByText(/healthy|deployed/);
    await user.click(screen.getByRole("button", { name: /^未启用\s*1$/ }));
    expect(screen.getByText("healthy", { selector: ".skill-title" })).toBeTruthy();
    expect(screen.queryByText("deployed")).toBeNull();
  });

  it("同一 Skill 的多平台启用合并为一行，详情栏可按位置停用", async () => {
    const user = userEvent.setup();
    start([], "current", [
      {
        name: "Claude Code", icon: "claude", exists: true, path: "/tmp/.claude/skills", paths: [], diagnostics: [],
        skills: [{
          ...healthy, name: "shared", path: "/tmp/.claude/skills/shared", ai: "Claude Code", aiIcon: "claude",
          source_type: "deployment", symlink_source: "/tmp/skillmate/shared",
        }],
      },
      {
        name: "Cursor", icon: "cursor", exists: true, path: "/tmp/.cursor/skills", paths: [], diagnostics: [],
        skills: [{
          ...healthy, name: "shared", path: "/tmp/.cursor/skills/shared", ai: "Cursor", aiIcon: "cursor",
          source_type: "deployment", symlink_source: "/tmp/skillmate/shared",
        }],
      },
    ]);
    const rows = (await screen.findAllByText("shared")).filter((node) => node.closest('[role="row"]'));
    expect(rows).toHaveLength(1);
    await user.click(rows[0]);
    const pane = screen.getByRole("complementary", { name: "shared 详情" });
    expect(within(pane).getAllByRole("button", { name: /停用在 .* 上的启用/ })).toHaveLength(2);
    expect(within(pane).queryByRole("button", { name: "停用 shared" })).toBeNull();
  });

  it("项目选择位于启用位置页的页头之下", async () => {
    const user = userEvent.setup();
    const { container } = start();
    await screen.findByText("healthy", { selector: ".skill-title" });
    expect(container.querySelector(".header").textContent).not.toContain("选择项目");
    await user.click(within(screen.getByRole("navigation")).getByRole("button", { name: /^启用位置/ }));
    expect(within(screen.getByRole("main")).getByText("选择项目")).toBeTruthy();
  });

  it("更新快照在详情栏提供一键回滚并复用两阶段确认", async () => {
    const user = userEvent.setup();
    invoke.mockImplementation(async (command, args = {}) => {
      if (command === "dashboard_inventory") return [[], [healthy]];
      if (command === "list_skill_snapshots") {
        return [{ snapshotDir: "/tmp/snapshot", ref: "old-ref", contentHash: "hash", createdAt: 1 }];
      }
      if (command === "preview_skill_rollback") {
        return {
          libraryPath: healthy.path,
          installedRef: "new-ref",
          latestRef: "old-ref",
          sourceDigest: "digest",
          canApply: true,
          blockedReason: null,
          warnings: [],
          suspiciousInstructions: [],
          impacts: [],
          files: [],
          omittedFiles: 0,
          planToken: "rollback-token",
        };
      }
      if (command === "apply_skill_rollback") return "已回滚到上一版本";
      if (command === "check_update") return { syncState: "current", hasUpdate: false, canCheck: true, canSync: true };
      if (["get_all_tags", "get_scenarios", "list_trashed_skills", "list_ignored_skills"].includes(command)) return [];
      if (command === "get_git_backup") return { enabled: false, repo_path: "", remote_url: "" };
      if (command === "get_library_settings") return { path: "/tmp/skillmate", configurable: true };
      if (command === "get_install_policy") return { mode: "warn" };
      throw new Error(`测试未配置命令：${command}`);
    });
    render(<I18nProvider><App /></I18nProvider>);
    const row = (await screen.findByText("healthy", { selector: ".skill-title" })).closest('[role="row"]');
    await user.click(row);
    const pane = screen.getByRole("complementary", { name: "healthy 详情" });
    expect(within(pane).getByText("上一版本 old-ref")).toBeTruthy();

    await user.click(within(pane).getByRole("button", { name: "回滚到上一版本" }));
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText(/old-ref/)).toBeTruthy();
    await user.click(within(dialog).getByRole("button", { name: "确认回滚" }));
    const applied = invoke.mock.calls.find(([command]) => command === "apply_skill_rollback");
    expect(applied?.[1]).toEqual({ path: healthy.path, planToken: "rollback-token" });
  });

  it("迟到的全量快照不覆盖场景局部更新", async () => {
    const user = userEvent.setup();
    start([healthy]);
    await screen.findByText("healthy", { selector: ".skill-title" });
    let releaseScenarios;
    invoke.mockImplementation(async (command, args) => {
      if (command === "dashboard_inventory") return [[], [healthy]];
      if (command === "get_all_tags") return [];
      // get_scenarios 挂起模拟在途快照；回包内容不含新场景，也不含刚删除的场景。
      if (command === "get_scenarios") return new Promise((resolve) => { releaseScenarios = () => resolve([]); });
      if (command === "list_ignored_skills") return [];
      if (command === "get_git_backup") return { enabled: false, repo_path: "", remote_url: "" };
      if (command === "create_scenario") return { id: "new", name: args.name, skill_ids: args.skillIds };
      throw new Error(`测试未配置命令：${command}`);
    });
    await user.click(screen.getByRole("button", { name: "刷新" }));
    await user.click(within(screen.getByRole("navigation")).getByRole("button", { name: "应用场景" }));
    await user.click(screen.getByRole("button", { name: "新建场景" }));
    await user.type(screen.getByLabelText("场景名称"), "新场景");
    await user.click(screen.getByRole("button", { name: "创建" }));
    expect(screen.getByText("新场景")).toBeTruthy();
    releaseScenarios();
    await waitFor(() => expect(screen.queryByText("加载中...")).toBeNull());
    expect(screen.getByText("新场景")).toBeTruthy();
  });

  it("迟到的全量快照不会让已删除场景复活", async () => {
    const user = userEvent.setup();
    const oldScenario = { id: "old", name: "旧场景", skill_ids: [] };
    let getScenarios = () => [oldScenario];
    let releaseScenarios;
    invoke.mockImplementation(async (command) => {
      if (command === "dashboard_inventory") return [[], [healthy]];
      if (command === "get_all_tags") return [];
      if (command === "get_scenarios") return getScenarios();
      if (command === "list_ignored_skills") return [];
      if (command === "get_git_backup") return { enabled: false, repo_path: "", remote_url: "" };
      if (command === "delete_scenario") return "已删除";
      throw new Error(`测试未配置命令：${command}`);
    });
    render(<I18nProvider><App /></I18nProvider>);
    await screen.findByText("healthy", { selector: ".skill-title" });
    // 刷新在途（get_scenarios 挂起），回包内容是删除前的旧清单。
    getScenarios = () => new Promise((resolve) => { releaseScenarios = () => resolve([oldScenario]); });
    await user.click(screen.getByRole("button", { name: "刷新" }));
    await user.click(within(screen.getByRole("navigation")).getByRole("button", { name: "应用场景" }));
    expect(screen.getByText("旧场景")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: "删除场景 旧场景" }));
    expect(screen.queryByText("旧场景")).toBeNull();
    releaseScenarios();
    await waitFor(() => expect(screen.queryByText("加载中...")).toBeNull());
    expect(screen.queryByText("旧场景")).toBeNull();
  });

  it("忽略列表的乱序回包以最后一次写入为准", async () => {
    const user = userEvent.setup();
    const unmanaged = (name, path) => ({
      ...healthy, name, path, managed_by_app: false,
      source_type: "local", origin_kind: "local", sync_state: "unprobed", can_check: false,
    });
    const first = unmanaged("alpha", "/tmp/skillmate/alpha");
    const second = unmanaged("beta", "/tmp/skillmate/beta");
    start([first, second]);
    await screen.findByText("alpha", { selector: ".skill-title" });
    let releaseFirstList;
    let listCalls = 0;
    invoke.mockImplementation(async (command, args) => {
      if (command === "dashboard_inventory") return [[], [first, second]];
      if (command === "get_all_tags") return [];
      if (command === "get_scenarios") return [];
      if (command === "get_git_backup") return { enabled: false, repo_path: "", remote_url: "" };
      if (command === "list_ignored_skills") {
        listCalls += 1;
        // 第一次忽略的列表回包慢于第二次：乱序到达时不得覆盖最新一次写入。
        if (listCalls === 1) return new Promise((resolve) => { releaseFirstList = () => resolve([first.path]); });
        return [first.path, second.path];
      }
      if (command === "set_skill_ignore") return "已忽略";
      throw new Error(`测试未配置命令：${command}`);
    });
    const rowOf = (name) => screen.getByText(name, { selector: ".skill-title" }).closest('[role="row"]');
    const ignore = async (name) => {
      await user.click(within(rowOf(name)).getByRole("button", { name: `${name} 的更多操作` }));
      await user.click(within(rowOf(name)).getByRole("button", { name: "忽略此条目" }));
    };
    await ignore("alpha");
    await ignore("beta");
    await screen.findByRole("button", { name: /^已忽略\s*2$/ });
    releaseFirstList();
    // 宏任务边界确保乱序回包的处理与 React 提交已完成，再断言最终状态。
    await act(async () => { await new Promise((resolve) => setTimeout(resolve, 0)); });
    expect(screen.queryByText("alpha", { selector: ".skill-title" })).toBeNull();
    expect(screen.queryByText("beta", { selector: ".skill-title" })).toBeNull();
    expect(screen.getByRole("button", { name: /^已忽略\s*2$/ })).toBeTruthy();
  });
});
