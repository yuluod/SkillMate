import React from "react";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import App from "../App.jsx";
import ModalShell from "./ModalShell.jsx";
import { I18nProvider } from "../lib/i18n.jsx";
import { MOTION, trackTriggers } from "../lib/motion.mjs";

// jsdom 没有 Web Animations 也没有布局：这里装上可控的 animate（记录关键帧、下一宏任务结束、可取消）
// 与按元素解析的几何，让过渡代码走到真实路径上。
const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}), emit: vi.fn() }));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: vi.fn(async () => "0.0.17") }));
vi.mock("@tauri-apps/plugin-updater", () => ({ check: vi.fn(async () => null) }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }));

const rect = (left, top, width, height) => ({ left, top, width, height, right: left + width, bottom: top + height, x: left, y: top });
const transforms = (calls) => calls.map((call) => call.keyframes.map((frame) => frame.transform ?? `opacity:${frame.opacity}`));

// 测试声明的布局：技能库列表、筛选片、导航、触发按钮与弹窗的位置。
const layout = {
  content: rect(0, 62, 1000, 638),
  navItems: rect(0, 62, 200, 300),
  nav: { 概览: rect(0, 62, 200, 42), 技能库: rect(0, 109, 200, 42), 应用场景: rect(0, 156, 200, 42) },
  statusFilters: rect(40, 200, 400, 32),
  chips: { 全部: rect(40, 200, 80, 32), 需处理: rect(130, 200, 90, 32), 可更新: rect(230, 200, 90, 32) },
  list: rect(0, 300, 700, 300),
  rows: {},
  modal: rect(300, 262, 440, 400),
  buttons: { "添加 Skill": rect(900, 72, 100, 34), 可更新: rect(300, 150, 180, 70) },
};

function inlineRect(element) {
  if (!element.style.width) return rect(0, 0, 0, 0);
  const parent = element.parentElement?.getBoundingClientRect() || rect(0, 0, 0, 0);
  return rect(
    Number.parseFloat(element.style.left) + parent.left,
    Number.parseFloat(element.style.top) + parent.top,
    Number.parseFloat(element.style.width),
    Number.parseFloat(element.style.height)
  );
}

function resolveRect(element) {
  if (element.classList.contains("filter-indicator") || element.classList.contains("nav-capsule")) return inlineRect(element);
  if (element.matches(".skill-row")) return layout.rows[element.querySelector(".skill-title")?.textContent] || null;
  if (element.matches(".library-row .skill-title")) return rect(10, 118, 120, 18);
  if (element.matches(".library-row .library-skill-icon")) return rect(10, 140, 32, 36);
  if (element.matches(".skill-pane-id h2")) return rect(720, 120, 300, 26);
  if (element.matches(".skill-pane-head .library-skill-icon")) return rect(680, 120, 40, 44);
  if (element.matches(".modal")) return layout.modal;
  if (element.matches(".nav-items")) return layout.navItems;
  if (element.matches(".nav-item")) return layout.nav[element.querySelector(".nav-label")?.textContent] || null;
  if (element.matches(".skills-status-filters")) return layout.statusFilters;
  if (element.matches(".skills-status-filters .filter-chip")) return layout.chips[element.textContent.replace(/\d+$/, "")] || null;
  if (element.matches(".library-list")) return layout.list;
  if (element.matches(".content")) return layout.content;
  if (element.matches(".dash-stats .stat")) return layout.buttons.可更新;
  if (element.matches("button")) return layout.buttons[element.getAttribute("aria-label") || element.textContent.trim()] || null;
  return null;
}

const original = { animate: Element.prototype.animate, rect: Element.prototype.getBoundingClientRect };
let calls;

function installMotion() {
  calls = [];
  Element.prototype.animate = function animate(keyframes, options) {
    const call = { element: this, keyframes, options, cancelled: false, finished: null };
    let resolve;
    let reject;
    call.finished = new Promise((res, rej) => { resolve = res; reject = rej; });
    call.cancel = () => { call.cancelled = true; reject(new Error("aborted")); };
    call.finish = () => { if (!call.cancelled) resolve(); };
    calls.push(call);
    return call;
  };
  Element.prototype.getBoundingClientRect = function getBoundingClientRect() {
    const resolved = resolveRect(this);
    return resolved || rect(0, 0, 0, 0);
  };
}

const on = (selector) => calls.filter((call) => call.element.matches?.(selector));
// 让所有进行中的动画走到终点；wait 用于等待定时器触发的清理（如离场副本移除）。
const finishMotion = () => act(async () => {
  calls.forEach((call) => call.finish());
  await new Promise((resolve) => setTimeout(resolve, 0));
});
const wait = (ms) => act(async () => { await new Promise((resolve) => setTimeout(resolve, ms)); });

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

function start(skills = [healthy, risky], hash = "/#/skills", { reduced = false } = {}) {
  window.history.replaceState({}, "", hash);
  localStorage.clear();
  localStorage.setItem("skillmate-language", "zh-CN");
  localStorage.setItem("skillmate-auto-check-updates", "false");
  vi.stubGlobal("matchMedia", vi.fn((query) => ({
    matches: reduced && query.includes("reduce"), addEventListener: vi.fn(), removeEventListener: vi.fn(),
  })));
  invoke.mockImplementation(async (command, args) => {
    if (command === "dashboard_inventory") return [[], skills];
    if (["get_all_tags", "get_scenarios", "list_trashed_skills", "list_ignored_skills"].includes(command)) return [];
    if (command === "get_git_backup") return { enabled: false, repo_path: "", remote_url: "" };
    if (command === "get_library_settings") return { path: "/tmp/skillmate", configurable: true };
    if (command === "get_install_policy") return { mode: "warn" };
    if (command === "check_updates") return args.paths.map((path) => ({
      path, syncState: "current", hasUpdate: false, canCheck: true, canSync: false,
    }));
    throw new Error(`测试未配置命令：${command}`);
  });
  return render(<I18nProvider><App /></I18nProvider>);
}

beforeEach(() => {
  layout.rows = { healthy: rect(0, 320, 700, 56), risky: rect(0, 376, 700, 56) };
  installMotion();
  trackTriggers(document);
});
afterEach(() => {
  Element.prototype.animate = original.animate;
  Element.prototype.getBoundingClientRect = original.rect;
  vi.unstubAllGlobals();
});

describe("连续性过渡", () => {
  it("筛选片切换：胶囊落到新片并从上一片反向过渡；留下的行移到新坐标，被筛掉的行在原位淡出", async () => {
    const user = userEvent.setup();
    start();
    await screen.findByText("healthy", { selector: ".skill-title" });
    const indicator = document.querySelector(".filter-indicator");
    expect(indicator.style).toMatchObject({ left: "0px", width: "80px" });

    // 切到「需处理」后只剩 risky，它上移到 healthy 原来的位置。
    layout.rows = { risky: rect(0, 320, 700, 56) };
    await user.click(screen.getByRole("button", { name: /^需处理/ }));

    expect(indicator.style).toMatchObject({ left: "90px", width: "90px" });
    expect(transforms(on(".filter-indicator"))).toEqual([
      ["translate(-90px, 0px) scale(0.89, 1)", "translate(-54px, 0px) scale(1.6, 0.85)", "none"],
    ]);
    expect(on(".filter-indicator")[0].keyframes[0].transformOrigin).toBe("left bottom");

    const riskyRow = screen.getByText("risky", { selector: ".skill-title" }).closest(".skill-row");
    expect(transforms(calls.filter((call) => call.element === riskyRow)).at(-1)[0]).toBe("translate(0px, 56px) scale(1, 1)");
    expect(riskyRow.style.zIndex).toBe("3");
    const ghost = document.querySelector(".library-list > [aria-hidden='true']");
    expect(ghost).not.toBeNull();
    expect(ghost.querySelector(".skill-title").textContent).toBe("healthy");
    expect(ghost.style).toMatchObject({ position: "absolute", top: "20px", pointerEvents: "none" });
    expect(calls.filter((call) => call.element === ghost)[0].options).toMatchObject({ duration: MOTION.flipMs * 0.3, fill: "forwards" });

    // 动画结束后副本移除、层级恢复。
    await finishMotion();
    expect(document.querySelector(".library-list > [aria-hidden='true']")).toBeNull();
    expect(riskyRow.style.zIndex).toBe("");
  });

  it("列表滚动后切换筛选片，胶囊起点跟随当前可见位置", async () => {
    const user = userEvent.setup();
    start();
    await screen.findByText("healthy", { selector: ".skill-title" });
    const indicator = document.querySelector(".filter-indicator");
    // 页面向上滚了 60px：筛选片整体上移。
    layout.statusFilters = rect(40, 140, 400, 32);
    layout.chips = { 全部: rect(40, 140, 80, 32), 需处理: rect(130, 140, 90, 32) };
    await user.click(screen.getByRole("button", { name: /^需处理/ }));
    expect(transforms(on(".filter-indicator"))).toEqual([["translate(-90px, 0px) scale(0.89, 1)", expect.any(String), "none"]]);
  });

  it("点击行：详情标题从行标题位置缩放到位，正文在位移过半后淡入", async () => {
    const user = userEvent.setup();
    start();
    await screen.findByText("healthy", { selector: ".skill-title" });
    // 宽窗口默认选中首个条目，点第二个才会切换详情。
    await user.click(screen.getByText("risky", { selector: ".skill-title" }).closest(".skill-row"));
    const pane = screen.getByRole("complementary", { name: "risky 详情" });
    const title = within(pane).getByRole("heading", { name: "risky" });
    expect(transforms(calls.filter((call) => call.element === title)).at(-1)[0]).toBe("translate(-710px, -2px) scale(0.4, 0.69)");
    const body = calls.find((call) => call.element === pane.querySelector(".library-detail-body"));
    expect(body.options.delay).toBe(260 * 0.5);
    expect(body.options.fill).toBe("backwards");
  });

  it("主导航切换：胶囊从上一个入口过渡，页面内容从同侧进入", async () => {
    const user = userEvent.setup();
    start();
    await screen.findByText("healthy", { selector: ".skill-title" });
    const capsule = document.querySelector(".nav-capsule");
    expect(capsule.style).toMatchObject({ top: "47px", height: "42px" });
    calls.length = 0;
    await user.click(within(screen.getByRole("navigation")).getByRole("button", { name: "应用场景" }));
    expect(capsule.style).toMatchObject({ top: "94px" });
    expect(transforms(on(".nav-capsule"))).toEqual([["translate(0px, -47px) scale(1, 1)", "translate(0px, -28.2px) scale(0.85, 1.6)", "none"]]);
    const content = on(".content")[0];
    expect(content.keyframes[0]).toMatchObject({ opacity: 0, transform: "translateY(8px)" });
  });

  it("弹窗自触发按钮生长，关闭时先缩回再卸载，重复点击不重复关闭", async () => {
    const user = userEvent.setup();
    start();
    await screen.findByText("healthy", { selector: ".skill-title" });
    calls.length = 0;
    await user.click(screen.getByRole("button", { name: "添加 Skill" }));
    const dialog = await screen.findByRole("dialog");
    const panel = dialog.closest(".modal") || dialog;
    const grow = calls.find((call) => call.element === panel);
    // 面板已摆在 (300, 262)，先呈现为触发按钮 (900, 72, 100×34) 的位置与尺寸。
    expect(grow.keyframes[0]).toMatchObject({ transform: "translate(600px, -190px) scale(0.23, 0.09)", transformOrigin: "top left" });
    expect(grow.keyframes.at(-1).transform).toBe("none");
    expect(panel.style.animation).toBe("none");
    const head = calls.find((call) => call.element === panel.querySelector(".modal-head"));
    expect(head.options).toMatchObject({ delay: MOTION.expandMs * 0.5, fill: "backwards" });

    calls.length = 0;
    await user.click(within(panel).getByRole("button", { name: "关闭" }));
    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(panel.style.pointerEvents).toBe("none");
    expect(transforms(calls.filter((call) => call.element === panel))).toEqual([
      ["none", "translate(600px, -190px) scale(0.23, 0.09)"],
    ]);
    // 退出进行中再点一次：不重复触发。
    fireEvent.click(within(panel).getByRole("button", { name: "关闭" }));
    expect(calls.filter((call) => call.element === panel)).toHaveLength(1);
    await finishMotion();
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("父级拒绝关闭时弹窗恢复可见与可点", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    function Host() {
      const [open, setOpen] = React.useState(false);
      return (
        <I18nProvider>
          <button type="button" aria-label="添加 Skill" onClick={() => setOpen(true)}>open</button>
          {open && <ModalShell title="标题" onClose={onClose}>内容</ModalShell>}
        </I18nProvider>
      );
    }
    render(<Host />);
    await user.click(screen.getByRole("button", { name: "添加 Skill" }));
    const panel = document.querySelector(".modal");
    expect(calls.some((call) => call.element === panel)).toBe(true);
    calls.length = 0;
    await user.click(screen.getByRole("button", { name: "关闭" }));
    const exit = calls.find((call) => call.element === panel);
    expect(exit).toBeTruthy();
    expect(onClose).not.toHaveBeenCalled();
    // 缩回动画结束后才通知父级；父级没有卸载弹窗，稍后撤回退出动画恢复可见。
    await finishMotion();
    expect(onClose).toHaveBeenCalledTimes(1);
    await wait(80);
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(document.querySelector(".modal")).toBe(panel);
    expect(exit.cancelled).toBe(true);
    expect(panel.style.pointerEvents).toBe("");
  });

  it("减弱动态效果：移除位移与缩放，弹窗直接关闭", async () => {
    const user = userEvent.setup();
    start([healthy, risky], "/#/skills", { reduced: true });
    await screen.findByText("healthy", { selector: ".skill-title" });
    layout.rows = { risky: rect(0, 320, 700, 56) };
    calls.length = 0;
    await user.click(screen.getByRole("button", { name: /^需处理/ }));
    expect(document.querySelector(".filter-indicator").style.left).toBe("90px");
    expect(on(".filter-indicator")).toHaveLength(0);
    expect(on(".skill-row").some((call) => call.keyframes.some((frame) => frame.transform && frame.transform !== "none"))).toBe(false);
    expect(document.querySelector(".library-list > [aria-hidden='true']")).toBeNull();

    calls.length = 0;
    await user.click(screen.getByRole("button", { name: "添加 Skill" }));
    const panel = (await screen.findByRole("dialog")).closest(".modal");
    expect(calls.filter((call) => call.element === panel)).toHaveLength(0);
    expect(panel.style.animation).not.toBe("none");
    await user.click(within(panel).getByRole("button", { name: "关闭" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("概览统计卡跳转：筛选片从统计卡延续过来，胶囊直接落位", async () => {
    const user = userEvent.setup();
    start([healthy, risky], "/#/dashboard");
    layout.chips = { 全部: rect(40, 200, 80, 32), 可更新: rect(230, 200, 90, 32) };
    // 等概览渲染完成再取状态摘要。
    const stats = await screen.findByLabelText("本机 Skill 状态摘要");
    calls.length = 0;
    // 状态摘要里第三个按钮是「可更新」。
    await user.click(within(stats).getAllByRole("button")[2]);
    await screen.findByText("risky", { selector: ".skill-title" });
    await screen.findByRole("button", { name: /^可更新/ });
    const chip = screen.getByRole("button", { name: /^可更新/ });
    const indicator = document.querySelector(".filter-indicator");
    expect(indicator.style.left).toBe("190px");
    expect(on(".filter-indicator")).toHaveLength(0);
    // 统计卡 (300,150,180×70) 与筛选片 (230,200,90×32) 都换算到 .content 的坐标后比较。
    expect(transforms(calls.filter((call) => call.element === chip)).at(-1)[0]).toBe("translate(70px, -50px) scale(2, 2.19)");
  });
});
