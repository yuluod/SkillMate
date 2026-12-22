import { useCallback, useMemo, useState } from "react";
import {
  formatScenarioCopyText,
  normalizeScenarioSkillPaths,
  resolveScenarioSkills,
} from "./skillmate.mjs";
import { skillmateApi } from "./skillmateApi.js";
import { useI18n } from "./i18n.jsx";
import { toUserErrorMessage } from "./errorMessage.mjs";

export function useScenarioFlow({ scenarios, allSkills, selectableSkills, showToast, setScenarios, setView, invalidateSnapshot }) {
  const { t, language } = useI18n();
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [selectedPaths, setSelectedPaths] = useState([]);
  const [manualInput, setManualInput] = useState("");
  const [expandedId, setExpandedId] = useState("");
  const [activeId, setActiveId] = useState("");
  const [creating, setCreating] = useState(false);

  const active = useMemo(
    () => scenarios.find((scenario) => scenario.id === activeId) || null,
    [activeId, scenarios]
  );
  const details = useMemo(() => scenarios.reduce((result, scenario) => {
    result[scenario.id] = resolveScenarioSkills({ scenario, allSkills });
    return result;
  }, {}), [allSkills, scenarios]);

  const clearEditor = useCallback(() => {
    setName("");
    setDescription("");
    setSelectedPaths([]);
    setManualInput("");
  }, []);

  const togglePath = useCallback((path) => {
    setSelectedPaths((current) => (
      current.includes(path) ? current.filter((item) => item !== path) : [...current, path]
    ));
  }, []);

  const loadIntoEditor = useCallback((scenario) => {
    setName(t("scenario.copyName", { name: scenario.name }));
    setDescription(scenario.description || "");
    setSelectedPaths([...scenario.skill_ids]);
    setManualInput("");
    showToast(t("scenario.toast.loaded"), "success");
  }, [showToast, t]);

  const apply = useCallback((scenario) => {
    setActiveId(scenario.id);
    setView("skills");
    showToast(t("scenario.toast.applied", { name: scenario.name }), "success");
  }, [setView, showToast, t]);

  const create = useCallback(async () => {
    if (creating) return;
    setCreating(true);
    const skillIds = normalizeScenarioSkillPaths({
      selectedPaths,
      manualInput,
      skills: selectableSkills,
    });
    try {
      const created = await skillmateApi.scenarios.create({
        name: name || t("scenario.defaultName", { date: new Date().toLocaleDateString(language === "en" ? "en-US" : "zh-CN") }),
        description: description || t("scenario.defaultDescription"),
        skillIds,
      });
      invalidateSnapshot("scenarios");
      showToast(t("scenario.toast.created"), "success");
      clearEditor();
      setScenarios(current => [...current, created]);
      setView("scenarios");
    } catch (e) {
      showToast(t("scenario.toast.createFailed", { message: toUserErrorMessage(e, t("error.safeRetry")) }), "error");
    } finally {
      setCreating(false);
    }
  }, [clearEditor, creating, description, invalidateSnapshot, language, setScenarios, manualInput, name, selectableSkills, selectedPaths, setView, showToast, t]);

  const remove = useCallback(async (id) => {
    try {
      await skillmateApi.scenarios.delete(id);
      invalidateSnapshot("scenarios");
      if (activeId === id) setActiveId("");
      showToast(t("scenario.toast.deleted"), "success");
      setScenarios(current => current.filter(item => item.id !== id));
    } catch (e) {
      showToast(t("scenario.toast.deleteFailed", { message: toUserErrorMessage(e, t("error.safeRetry")) }), "error");
    }
  }, [activeId, invalidateSnapshot, setScenarios, showToast, t]);

  const copyPaths = useCallback(async (paths) => {
    const text = formatScenarioCopyText(paths);
    try {
      if (navigator.clipboard?.writeText) {
        await navigator.clipboard.writeText(text);
      } else {
        const textarea = document.createElement("textarea");
        textarea.value = text;
        document.body.appendChild(textarea);
        textarea.select();
        document.execCommand("copy");
        textarea.remove();
      }
      showToast(t("scenario.toast.copied"), "success");
    } catch (e) {
      showToast(t("scenario.toast.copyFailed", { message: toUserErrorMessage(e, t("error.safeRetry")) }), "error");
    }
  }, [showToast, t]);

  return {
    active,
    activeId,
    setActiveId,
    details,
    editor: {
      name,
      setName,
      description,
      setDescription,
      selectedPaths,
      manualInput,
      setManualInput,
      togglePath,
      clear: clearEditor,
      creating,
      create,
    },
    expandedId,
    setExpandedId,
    apply,
    loadIntoEditor,
    copyPaths,
    remove,
  };
}
