import { useCallback, useMemo, useRef, useState } from "react";
import { toUserErrorMessage } from "./errorMessage.mjs";
import { useI18n } from "./i18n.jsx";
import { skillmateApi } from "./skillmateApi.js";

const EMPTY_EDITOR = { open: false, skills: [], selected: [], mode: "replace" };

export function useTagFlow({ tags, setTags, confirmAction, showToast, loadData, setSelectedSkillPaths }) {
  const { t } = useI18n();
  const [tagEditor, setTagEditor] = useState(EMPTY_EDITOR);
  const [tagManagerOpen, setTagManagerOpen] = useState(false);
  const [newTagName, setNewTagName] = useState("");
  const [newTagColor, setNewTagColor] = useState("#58a6ff");
  const addTagPendingRef = useRef(false);

  const selectedTags = useMemo(
    () => tags.filter(tag => tag.selected).map(tag => tag.id),
    [tags]
  );

  function clearTags() {
    setTags(current => current.map(tag => ({ ...tag, selected: false })));
  }

  function toggleTag(id) {
    setTags(prev => prev.map(t => t.id === id ? { ...t, selected: !t.selected } : t));
  }

  async function addTag() {
    if (addTagPendingRef.current) return;
    if (!newTagName.trim()) { showToast(t("tags.enterName"), "error"); return; }
    addTagPendingRef.current = true;
    try {
      const tag = await skillmateApi.tags.add(newTagName.trim(), newTagColor);
      setTags(prev => [...prev, { ...tag, selected: false }]);
      setNewTagName("");
      setNewTagColor("#58a6ff");
      showToast(t("tags.added"), "success");
    } catch (e) { showToast(t("tags.addFailed", { message: toUserErrorMessage(e, t("error.safeRetry")) }), "error"); }
    finally { addTagPendingRef.current = false; }
  }

  async function updateTag(tagId, name, color) {
    const nextName = String(name || "").trim();
    if (!nextName) { showToast(t("tags.enterName"), "error"); return; }
    try {
      const updated = await skillmateApi.tags.update(tagId, nextName, String(color));
      setTags((current) => current.map((tag) => tag.id === tagId ? { ...tag, ...updated } : tag));
      showToast(t("tags.tagUpdated"), "success");
    } catch (e) {
      showToast(t("tags.tagUpdateFailed", { message: toUserErrorMessage(e, t("error.safeRetry")) }), "error");
    }
  }

  function requestDeleteTag(tag) {
    confirmAction(
      t("tags.deleteTitle"),
      t("tags.deleteConfirm", { name: tag.name }),
      async () => {
        try {
          await skillmateApi.tags.delete(tag.id);
          setTagEditor((current) => ({
            ...current,
            selected: current.selected.filter((id) => id !== tag.id),
          }));
          await loadData({ resetUpdates: false });
          showToast(t("tags.deleted"), "success");
        } catch (e) {
          showToast(t("tags.deleteFailed", { message: toUserErrorMessage(e, t("error.safeRetry")) }), "error");
        }
      },
      { confirmLabel: t("tags.delete") },
    );
  }

  const openTagEditor = useCallback((skillOrSkills) => {
    const batch = Array.isArray(skillOrSkills);
    const editorSkills = batch ? skillOrSkills : [skillOrSkills];
    setTagEditor({
      open: true,
      skills: editorSkills,
      selected: batch ? [] : [...(editorSkills[0]?.tags || [])],
      mode: batch ? "add" : "replace",
    });
  }, []);

  function toggleSkillTag(tagId) {
    setTagEditor((current) => ({
      ...current,
      selected: current.selected.includes(tagId)
        ? current.selected.filter((id) => id !== tagId)
        : [...current.selected, tagId],
    }));
  }

  async function saveSkillTags() {
    if (tagEditor.skills.length === 0) return;
    const results = await Promise.allSettled(tagEditor.skills.map((skill) => {
      const nextTags = tagEditor.mode === "add"
        ? [...new Set([...(skill.tags || []), ...tagEditor.selected])]
        : tagEditor.selected;
      return skillmateApi.tags.updateSkill(skill.path, nextTags);
    }));
    const failedCount = results.filter((result) => result.status === "rejected").length;
    const successCount = results.length - failedCount;
    if (failedCount === results.length) {
      showToast(t("tags.updateFailedSafe"), "error");
      return;
    }
    showToast(failedCount > 0
      ? t("tags.batchPartial", { success: successCount, failed: failedCount })
      : t(tagEditor.mode === "add" ? "tags.addedMany" : "tags.updated"), failedCount > 0 ? "warn" : "success");
    setTagEditor(EMPTY_EDITOR);
    setSelectedSkillPaths([]);
    await loadData({ resetUpdates: false });
  }

  return {
    selectedTags, toggleTag, clearTags, openTagEditor,
    openManager: () => setTagManagerOpen(true),
    editor: tagEditor.open ? {
      tagEditor, tags, toggleSkillTag, saveSkillTags,
      onClose: () => setTagEditor(EMPTY_EDITOR),
    } : null,
    manager: tagManagerOpen ? {
      tags, name: newTagName, color: newTagColor,
      setName: setNewTagName, setColor: setNewTagColor,
      onAdd: addTag, onUpdate: updateTag, onDelete: requestDeleteTag,
      onClose: () => setTagManagerOpen(false),
    } : null,
  };
}
