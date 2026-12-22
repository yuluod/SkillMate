import React, { useLayoutEffect, useMemo, useRef, useState } from "react";
import Icon from "./Icon.jsx";
import { AiAvatar } from "./InventoryViews.jsx";
import { useI18n } from "../lib/i18n.jsx";
import { SurfaceHeader } from "./SurfaceHeader.jsx";
import { buildSkillCardView } from "../lib/skillmate.mjs";
import { MOTION, animateElement, canAnimate, placementTransform, prefersReducedMotion, transformStyle } from "../lib/motion.mjs";

function skillHue(name = "") {
  let hash = 0;
  for (const ch of name) hash = (hash * 31 + ch.codePointAt(0)) % 360;
  return hash;
}

function formatHomePath(path) {
  return path
    .replace(/^\/Users\/[^/]+/, "~")
    .replace(/^[A-Za-z]:\\Users\\[^\\]+/i, "~");
}

function skillPlatforms(skill, unknownLabel) {
  if (Array.isArray(skill.availableIn) && skill.availableIn.length > 0) {
    return skill.availableIn;
  }
  return [{ name: skill.ai || unknownLabel, icon: skill.aiIcon || "" }];
}

export default function ScenarioView({ scenarios, skills, flow, onEnable, toolbar }) {
  const { t } = useI18n();
  const [query, setQuery] = useState("");
  const [editorOpen, setEditorOpen] = useState(false);
  const hasDraft = Boolean(
    flow.editor.name || flow.editor.description || flow.editor.manualInput || flow.editor.selectedPaths.length > 0
  );
  const showEditor = editorOpen || hasDraft;
  // 编辑器自「新建场景」按钮生长：点击时记下按钮矩形，卡片挂载后从该矩形缩放到位，内容在过半后淡入。
  const editorCardRef = useRef(null);
  const editorOriginRef = useRef(null);
  const editorClosingRef = useRef(null);
  const openEditor = (event) => {
    editorOriginRef.current = event.currentTarget.getBoundingClientRect();
    setEditorOpen(true);
  };
  const collapseEditor = () => {
    const card = editorCardRef.current;
    // 有草稿时「收起」只标记状态、编辑器保持显示（清空草稿后才关闭），与原有行为一致，此时不播退出动画。
    if (hasDraft || !card || !canAnimate(card) || prefersReducedMotion() || editorClosingRef.current) {
      setEditorOpen(false);
      return;
    }
    card.style.pointerEvents = "none";
    editorClosingRef.current = animateElement(card, [
      { transform: "none", opacity: 1, transformOrigin: "top right" },
      { transform: "translateY(-10px) scale(0.92)", opacity: 0, transformOrigin: "top right" },
    ], { duration: MOTION.menuMs * 0.7, easing: MOTION.move, fill: "forwards" });
    if (!editorClosingRef.current) {
      card.style.pointerEvents = "";
      setEditorOpen(false);
      return;
    }
    editorClosingRef.current.finished.catch(() => {}).finally(() => {
      setEditorOpen(false);
      // 退出期间若出现草稿，编辑器不会卸载：撤回退出动画恢复可见。
      if (card.isConnected) {
        editorClosingRef.current?.cancel();
        card.style.pointerEvents = "";
      }
      editorClosingRef.current = null;
    });
  };
  useLayoutEffect(() => {
    const card = editorCardRef.current;
    const from = editorOriginRef.current;
    editorOriginRef.current = null;
    const to = card?.getBoundingClientRect();
    if (!card || !from || !to || !from.width || !to.width) return;
    const grow = placementTransform(from, to);
    animateElement(card, [
      { transform: transformStyle(grow), transformOrigin: "top left" },
      { transform: "none", transformOrigin: "top left" },
    ], { duration: MOTION.expandMs, easing: MOTION.expand });
    Array.from(card.children).forEach((child) => animateElement(child, [{ opacity: 0 }, { opacity: 1 }], {
      duration: MOTION.expandMs * 0.5, delay: MOTION.expandMs * 0.5, easing: "ease", fill: "backwards",
    }));
  });
  const filteredSkills = useMemo(() => {
    const normalizedQuery = query.trim().toLocaleLowerCase();
    if (!normalizedQuery) return skills;
    return skills.filter((skill) => [
      skill.name,
      skill.ai,
      skill.path,
      ...(skill.availableIn || []).map((platform) => platform.name),
    ]
      .some((value) => String(value || "").toLocaleLowerCase().includes(normalizedQuery)));
  }, [query, skills]);
  const groupedSkills = useMemo(() => {
    const groups = new Map();
    for (const skill of filteredSkills) {
      const platforms = skillPlatforms(skill, t("common.unknown"));
      const shared = platforms.length > 1;
      const platform = shared ? t("scenarios.sharedPlatforms") : platforms[0].name;
      const groupKey = shared ? "shared" : `platform:${platform}`;
      const group = groups.get(groupKey);
      if (group) group.skills.push(skill);
      else groups.set(groupKey, {
        platform,
        icon: shared ? "" : platforms[0].icon,
        shared,
        skills: [skill],
      });
    }
    return [...groups.values()];
  }, [filteredSkills, t]);
  const selectedCount = flow.editor.selectedPaths.length;

  return (
    <div className="scenario-view view-shell">
      <SurfaceHeader
        title={t("nav.scenarios")}
        description={t("scenarios.subtitle")}
        meta={scenarios.length}
        actions={!showEditor && (
          <button className="btn btn-primary btn-sm" onClick={openEditor}><Icon name="plus" size={14} />{t("scenarios.editor")}</button>
        )}
      />
      {toolbar}
      {showEditor && (
      <section className="scenario-editor-card" ref={editorCardRef}>
        <header className="scenario-editor-head">
          <span className="scenario-editor-icon"><Icon name="scenarios" size={20} /></span>
          <div><h3>{t("scenarios.editor")}</h3><p>{t("scenarios.editorHint")}</p></div>
        </header>

        <div className="scenario-editor-layout">
          <div className="scenario-meta-panel">
            <div className="form"><label htmlFor="scenario-name">{t("scenarios.name")}</label><input id="scenario-name" value={flow.editor.name} onChange={event => flow.editor.setName(event.target.value)} placeholder={t("scenarios.namePlaceholder")} /></div>
            <div className="form"><label htmlFor="scenario-description">{t("scenarios.description")}</label><input id="scenario-description" value={flow.editor.description} onChange={event => flow.editor.setDescription(event.target.value)} placeholder={t("scenarios.descriptionPlaceholder")} /></div>
            <details className="scenario-manual-paths">
              <summary><Icon name="folder" size={15} /><span>{t("scenarios.manualPaths")}</span></summary>
              <p>{t("scenarios.manualPathsHint")}</p>
              <div className="form">
                <label className="visually-hidden" htmlFor="scenario-paths">{t("scenarios.manualPaths")}</label>
                <textarea id="scenario-paths" value={flow.editor.manualInput} onChange={event => flow.editor.setManualInput(event.target.value)} placeholder={t("scenarios.manualPathsPlaceholder")} />
              </div>
            </details>
          </div>

          <div className="scenario-picker-panel">
            <div className="scenario-picker-head">
              <div><strong>{t("scenarios.pick")}</strong><span>{t("scenarios.availableCount", { count: skills.length })}</span></div>
              <label className="scenario-skill-search">
                <span className="visually-hidden">{t("scenarios.search")}</span>
                <Icon name="search" size={15} />
                <input value={query} onChange={(event) => setQuery(event.target.value)} placeholder={t("scenarios.searchPlaceholder")} />
              </label>
            </div>
            <div className="scenario-skill-catalog" role="group" aria-label={t("scenarios.pick")}>
              {groupedSkills.map((group) => (
                <section key={group.platform} className="scenario-skill-group" role="group" aria-label={group.platform}>
                  <header className="scenario-skill-group-head">
                    {group.shared
                      ? <span className="scenario-shared-platform-icon"><Icon name="branch" size={15} /></span>
                      : <AiAvatar name={group.platform} brand={group.icon} size={24} />}
                    <strong>{group.platform}</strong>
                    <span>{group.skills.length}</span>
                  </header>
                  <div className="scenario-skill-rows">
                    {group.skills.map((skill) => {
                      const selected = flow.editor.selectedPaths.includes(skill.path);
                      const platforms = skillPlatforms(skill, t("common.unknown"));
                      const availabilityLabel = platforms.map((platform) => platform.name).join(t("common.listSeparator"));
                      return <label key={skill.path} className={`scenario-skill-row ${selected ? "selected" : ""}`}>
                        <input type="checkbox" checked={selected} onChange={() => flow.editor.togglePath(skill.path)} />
                        <span className="scenario-skill-copy">
                          <strong>{skill.name}</strong>
                          {platforms.length > 1 && <span className="scenario-skill-platforms">{availabilityLabel}</span>}
                          <small title={skill.path}>{formatHomePath(skill.path)}</small>
                        </span>
                        <span className="scenario-skill-state">
                          <Icon name={selected ? "check" : "plus"} size={13} />
                          {t(selected ? "scenarios.selected" : "scenarios.add")}
                        </span>
                      </label>;
                    })}
                  </div>
                </section>
              ))}
              {skills.length === 0 && <div className="scenario-picker-empty"><Icon name="skills" size={22} /><span>{t("scenarios.noChoices")}</span></div>}
              {skills.length > 0 && filteredSkills.length === 0 && <div className="scenario-picker-empty"><Icon name="search" size={22} /><span>{t("scenarios.noMatch")}</span></div>}
            </div>
          </div>
        </div>

        <footer className="scenario-editor-actions">
          <span>{t("scenarios.selectedCount", { count: selectedCount })}</span>
          <div className="card-actions">
            <button className="btn btn-secondary btn-sm" onClick={flow.editor.clear}>{t("scenarios.clear")}</button>
            <button className="btn btn-ghost btn-sm" onClick={collapseEditor}>{t("scenarios.editorCollapse")}</button>
            <button className="btn btn-primary btn-sm" disabled={flow.editor.creating} onClick={flow.editor.create}><Icon name="plus" size={14} />{t("scenarios.save")}</button>
          </div>
        </footer>
      </section>
      )}

      <div className="seclabel">{t("scenarios.saved")} · {scenarios.length}</div>
      <p className="seclabel-sub">{t("scenarios.enableHint")}</p>
      {scenarios.length === 0 ? (
        <div className="scenario-empty"><Icon name="scenarios" size={22} /><div><strong>{t("scenarios.empty")}</strong><p>{t("scenarios.emptyHint")}</p></div></div>
      ) : (
        <div className="skill-list">
          {scenarios.map((scenario) => {
            const details = flow.details[scenario.id] || [];
            const canEnable = details.length > 0 && details.every(item => item.exists && buildSkillCardView(item.skill, t).canEnable);
            const names = scenario.skill_ids
              .map(id => skills.find(entry => entry.path === id)?.name)
              .filter(Boolean);
            const metaParts = [
              scenario.description,
              t("scenarios.skillCount", { count: scenario.skill_ids.length }),
              scenario.created_at,
            ].filter(Boolean);
            return (
            <React.Fragment key={scenario.id}>
            <div className={`skill-row scenario-row${flow.expandedId === scenario.id ? " previewed" : ""}`}>
              <span className="skill-logo" style={{ "--hue": String(skillHue(scenario.name)) }} aria-hidden="true">{scenario.name.slice(0, 2)}</span>
              <div className="skill-copy">
                <div className="skill-name">
                  <span className="skill-title">{scenario.name}</span>
                  {onEnable && !canEnable && <span className="dot amber" title={t("scenarios.enableRequirement")} />}
                </div>
                <div className="skill-meta">
                  {metaParts.join(" · ")}
                  {onEnable && !canEnable && ` · ${t("scenarios.enableRequirement")}`}
                </div>
              </div>
              {names.length > 0 && (
                <div className="skill-badges">
                  {names.slice(0, 2).map(name => <span key={name} className="tag">{name}</span>)}
                  {names.length > 2 && <span className="tag more">+{names.length - 2}</span>}
                </div>
              )}
              <button className="btn btn-ghost btn-sm" onClick={() => flow.setExpandedId(flow.expandedId === scenario.id ? "" : scenario.id)}>{t(flow.expandedId === scenario.id ? "scenarios.collapse" : "scenarios.expand")}<Icon name="arrow" size={13} className={flow.expandedId === scenario.id ? "expanded" : ""} /></button>
              {onEnable && <button className={`btn btn-sm ${canEnable ? "btn-primary" : "btn-secondary"}`}
                disabled={!canEnable}
                title={t("scenarios.enableRequirement")}
                onClick={() => onEnable(details.map(item => item.skill))}>
                <Icon name="play" size={14} />{t("scenarios.enable")}
              </button>}
              <details className="registry-more skill-more">
                <summary className="btn btn-ghost btn-sm" role="button" aria-label={t("skills.moreActions", { name: scenario.name })}><Icon name="more" size={17} /></summary>
                <div className="registry-more-actions">
                  <button className="btn btn-ghost btn-sm" onClick={() => flow.apply(scenario)}><Icon name="search" size={14} />{t("scenarios.filter")}</button>
                  <button className="btn btn-ghost btn-sm" onClick={() => flow.loadIntoEditor(scenario)}><Icon name="edit" size={14} />{t("scenarios.load")}</button>
                  <button className="btn btn-ghost btn-sm" onClick={() => flow.copyPaths(scenario.skill_ids)}><Icon name="copy" size={14} />{t("scenarios.copyPaths")}</button>
                  <button className="btn btn-ghost btn-sm danger" onClick={() => flow.remove(scenario.id)} title={t("scenarios.remove", { name: scenario.name })} aria-label={t("scenarios.remove", { name: scenario.name })}><Icon name="trash" size={16} /></button>
                </div>
              </details>
            </div>
            {flow.expandedId === scenario.id && (
              <div className="scenario-detail-panel">
                {flow.details[scenario.id]?.map((item) => (
                  <div key={item.path} className={`scenario-path-row ${item.exists ? "" : "missing"}`}>
                    <div>
                      <strong>{item.skill?.name || t("scenarios.missingSkill")}</strong>
                      <div className="card-path scenario-detail-path">{formatHomePath(item.path)}</div>
                    </div>
                    <span className={`tag more ${item.exists ? "" : "warn"}`}>{item.exists ? (item.skill?.ai || t("scenarios.exists")) : t("scenarios.missing")}</span>
                  </div>
                ))}
              </div>
            )}
            </React.Fragment>
            );
          })}
        </div>
      )}
    </div>
  );
}
