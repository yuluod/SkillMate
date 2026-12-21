import { act, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { I18nProvider } from "./i18n.jsx";
import { useTrashFlow } from "./useTrashFlow.js";

const inventory = vi.hoisted(() => ({
  listTrashedSkills: vi.fn(), trashSkill: vi.fn(), restoreTrash: vi.fn(),
}));
vi.mock("./skillmateApi.js", () => ({ skillmateApi: { inventory } }));

beforeEach(() => {
  vi.useFakeTimers();
  vi.resetAllMocks();
  inventory.listTrashedSkills.mockResolvedValue([]);
});
afterEach(() => vi.useRealTimers());

it("撤销失败后按原截止时间刷新暂存区", async () => {
  const receipt = { name: "a", token: "a1", expiresAt: Date.now() + 1000 };
  inventory.listTrashedSkills.mockResolvedValueOnce([receipt]);
  inventory.restoreTrash.mockRejectedValueOnce(new Error("原位置已有新内容"));
  const { result } = setup();
  await act(async () => { await vi.advanceTimersByTimeAsync(400); });
  await act(result.current.undoTrash);
  expect(result.current.trashReceipt).toEqual(receipt);
  await act(async () => { await vi.advanceTimersByTimeAsync(599); });
  expect(inventory.listTrashedSkills).toHaveBeenCalledTimes(1);
  await act(async () => { await vi.advanceTimersByTimeAsync(2); });
  expect(inventory.listTrashedSkills).toHaveBeenCalledTimes(2);
  expect(result.current.trashReceipt).toBeNull();
});

function setup() {
  const actions = { confirmAction: vi.fn(), loadData: vi.fn(), setLoading: vi.fn(), showToast: vi.fn() };
  const { result } = renderHook(() => useTrashFlow(actions), { wrapper: I18nProvider });
  return { result, actions };
}

it("启动恢复的暂存条目到期后继续显示下一条", async () => {
  const first = { name: "a", token: "a1", expires_at: Date.now() + 1000 };
  const next = { name: "b", token: "b1", expires_at: Date.now() + 2000 };
  inventory.listTrashedSkills.mockResolvedValueOnce([first, next]).mockResolvedValueOnce([next]);
  const { result } = setup();
  await act(async () => {});
  expect(result.current.trashReceipt).toEqual(first);
  await act(async () => { await vi.advanceTimersByTimeAsync(1001); });
  expect(inventory.listTrashedSkills).toHaveBeenCalledTimes(2);
  expect(result.current.trashReceipt).toEqual(next);
});

it("新移除的条目撤销失败后可重试，成功后不会再被定时清理", async () => {
  inventory.trashSkill.mockResolvedValue({ name: "a", token: "a1", expiresAt: Date.now() + 1000 });
  inventory.restoreTrash.mockRejectedValueOnce(new Error("原位置已有新内容")).mockResolvedValueOnce("已恢复");
  const { result, actions } = setup();
  await act(async () => { await result.current.remove("/a", "a"); });
  const confirm = actions.confirmAction.mock.calls[0][2];
  await act(confirm);
  await act(result.current.undoTrash);
  expect(result.current.trashReceipt.token).toBe("a1");
  await act(result.current.undoTrash);
  expect(inventory.restoreTrash.mock.calls).toEqual([["a1"], ["a1"]]);
  expect(result.current.trashReceipt).toBeNull();
  await act(async () => { await vi.advanceTimersByTimeAsync(1001); });
  expect(inventory.listTrashedSkills).toHaveBeenCalledTimes(2);
});
