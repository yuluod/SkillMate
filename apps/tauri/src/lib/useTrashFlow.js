import { useCallback, useEffect, useState } from "react";
import { toUserErrorMessage } from "./errorMessage.mjs";
import { useI18n } from "./i18n.jsx";
import { skillmateApi } from "./skillmateApi.js";

export function useTrashFlow({ confirmAction, loadData, setLoading, showToast }) {
  const { t } = useI18n();
  const [trashReceipt, setTrashReceipt] = useState(null);

  // 后端按到期时间排序，依次显示跨重启保留的撤销条。
  const refreshTrashState = useCallback(async () => {
    try {
      const entries = await skillmateApi.inventory.listTrashedSkills();
      setTrashReceipt(current => current ?? entries[0] ?? null);
    } catch {
      // 列表读取失败时保留当前撤销条。
    }
  }, []);

  useEffect(() => {
    refreshTrashState();
  }, [refreshTrashState]);

  useEffect(() => {
    if (!trashReceipt) return;
    const expiresAt = Number(trashReceipt.expiresAt ?? trashReceipt.expires_at);
    if (!Number.isFinite(expiresAt) || expiresAt <= 0) return;
    // Core 在超过截止时间后才清理过期记录，并返回下一批可撤销条目。
    const timer = setTimeout(() => {
      setTrashReceipt(null);
      refreshTrashState();
    }, Math.max(0, expiresAt + 1 - Date.now()));
    return () => clearTimeout(timer);
  }, [trashReceipt, refreshTrashState]);

  const remove = useCallback(async (path, name, availableIn = []) => {
    const sharedWarning = availableIn.length > 1
      ? t("trash.shared", { assistants: availableIn.map((assistant) => assistant.name).join(t("common.listSeparator")) })
      : "";
    confirmAction(t("trash.title"), t("trash.message", { name, shared: sharedWarning }), async () => {
      setLoading(true);
      try {
        const receipt = await skillmateApi.inventory.trashSkill(path);
        setTrashReceipt(receipt);
        showToast(t("trash.done", { name }), "success");
        await loadData();
      } catch (e) { showToast(t("trash.failed", { message: toUserErrorMessage(e, t("error.safeRetry")) }), "error"); }
      finally { setLoading(false); }
    }, { confirmLabel: t("trash.action") });
  }, [confirmAction, loadData, setLoading, showToast, t]);

  async function undoTrash() {
    if (!trashReceipt) return;
    setTrashReceipt(null);
    try {
      await skillmateApi.inventory.restoreTrash(trashReceipt.token);
    } catch (error) {
      setTrashReceipt(current => current ?? trashReceipt);
      showToast(t("trash.restoreFailed", { message: toUserErrorMessage(error, t("error.safeRetry")) }), "error");
      return;
    }
    showToast(t("trash.restored", { name: trashReceipt.name }), "success");
    await Promise.all([loadData(), refreshTrashState()]);
  }

  return { trashReceipt, remove, undoTrash };
}
