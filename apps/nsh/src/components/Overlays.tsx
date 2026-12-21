// 全局浮层:toast / 确认弹窗 / 撤销条 / 安装弹窗 / 更新预览弹窗。
// App 底部挂一次;signal 读取全部在 JSX 调用链上。
import { Text, View, token } from "nsh";
import { Input } from "nsh/base";
import { t } from "nsh/i18n";
import { skinStyle, toneColor } from "../theme";
import { mode, skin } from "../state";
import { Icon } from "./Icon";
import {
  adoptApplying, adoptAssistant, adoptError, adoptOpen, adoptPath, adoptPreview, adoptPreviewing,
  applyDriftSync, applyRollback, applyTagsToSelection, applyUpdate, closeInstallFlow,
  confirmBusy, confirmState, createScenarioNow, createTag, createTemplateSkill, deleteTagConfirm,
  driftApplying, driftState, installApplying,
  installContext, installError, installOpen, installPreview, installPreviewing, installMarketItem,
  marketError, marketItems, marketLoading, marketOpen, marketQuery, openScenarioCreate,
  rollbackApplying, rollbackState, runAdoptApply, runAdoptPreview, runInstallApply, runInstallPreview,
  runMarketSearch,
  scenarioCreateOpen, scenarioBusy, scenarioDescDraft, scenarioNameDraft, scenarioSelected,
  settleConfirm, TAG_COLORS, tagBusy, tagColorDraft, tagEditorBusy, tagEditorOpen, tagEditorSelection,
  templateBusy, templateDescDraft, templateErrors, templateNameDraft, templateOpen,
  tagNameDraft, tagManagerOpen, toast, undoBar, undoTrash, updateApplying, updatePreviewState,
} from "../flows";
import { tags } from "../state";

function sheet(children: ReturnType<typeof View>) {
  return (
    <View
      style={{
        position: "absolute",
        left: 0, right: 0, top: 0, bottom: 0,
        backgroundColor: "rgba(0,0,0,0.45)",
        alignItems: "center",
        justifyContent: "center",
      }}
      role="dialog"
    >
      <View
        style={{
          width: 560,
          maxWidth: "92%",
          maxHeight: "86%",
          backgroundColor: token("card"),
          borderWidth: skinStyle(skin()).borderWidth,
          borderColor: token("border"),
          borderRadius: skinStyle(skin()).radius,
          padding: 18,
          gap: 12,
        }}
      >
        {children}
      </View>
    </View>
  );
}

function renderInstallModal() {
  if (!installOpen()) return null;
  const context = installContext();
  const preview = installPreview();
  const error = installError();
  const primaryLabel = installApplying()
    ? t("common.loading")
    : preview?.can_apply
      ? (context.workflow === "enable" ? t("install.action.enable") : t("install.action.add"))
      : installPreviewing()
        ? t("install.action.analyzing")
        : t("install.action.analyze");
  return sheet(
    <View style={{ gap: 12 }}>
      <Text style={{ color: token("foreground"), fontSize: 15, fontWeight: "650" }}>
        {context.workflow === "enable" ? t("enable.title") : t("install.title")}
      </Text>
      <View style={{ flexDirection: "row", gap: 8 }}>
        {context.workflow === "add" ? <View style={{ flex: 1, gap: 4 }}>
          <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{t("install.source")}</Text>
          <Input
            value={context.packageValue}
            onChange={({ value }: { value: string }) => {
              installContext.set({ ...context, packageValue: value, preferredSkillId: "" });
              installPreview.set(null);
            }}
            placeholder={t("install.sourcePlaceholder")}
            style={{
              backgroundColor: token("background"),
              color: token("foreground"),
              borderWidth: skinStyle(skin()).borderWidth,
              borderColor: token("border"),
              borderRadius: skinStyle(skin()).radius,
              paddingHorizontal: 10,
              paddingVertical: 7,
              fontSize: 12,
            }}
          />
        </View> : <View style={{ flex: 1, gap: 4 }}>
          <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{t("install.assistant")}</Text>
          <Input
            value={context.assistantName}
            onChange={({ value }: { value: string }) => {
              installContext.set({ ...context, assistantName: value });
              installPreview.set(null);
            }}
            placeholder="Claude Code"
            style={{
              backgroundColor: token("background"),
              color: token("foreground"),
              borderWidth: skinStyle(skin()).borderWidth,
              borderColor: token("border"),
              borderRadius: skinStyle(skin()).radius,
              paddingHorizontal: 10,
              paddingVertical: 7,
              fontSize: 12,
            }}
          />
        </View>}
      </View>
      {context.workflow === "enable" ? <View style={{ flexDirection: "row", gap: 8 }}>
        {(["copy", "symlink"] as const).map((modeValue) => {
          const label = modeValue === "copy" ? t("install.scope.global") : t("install.scope.project");
          const active = context.installMode === modeValue;
          return (
            <Text
              role="button"
              accessibilityLabel={label}
              accessibilityState={active ? { selected: true } : undefined}
              onPress={() => {
                installContext.set({ ...context, installMode: modeValue, projectPath: "" });
                installPreview.set(null);
              }}
              style={{
                color: active ? token("primary") : token("muted-foreground"),
                fontSize: 12,
                fontWeight: active ? "650" : "400",
                paddingHorizontal: 8,
                paddingVertical: 3,
              }}
            >
              {label}
            </Text>
          );
        })}
      </View> : null}
      {context.installMode === "symlink" ? (
        <Input value={context.projectPath} placeholder={t("install.projectPath")}
          onChange={({ value }: { value: string }) => {
            installContext.set({ ...context, projectPath: value });
            installPreview.set(null);
          }} />
      ) : null}
      {preview ? (
        <View style={{ gap: 4 }}>
          <Text style={{ color: preview.can_apply ? toneColor(skin(), "success", mode()) : toneColor(skin(), "error", mode()), fontSize: 12 }}>
            {preview.message}
          </Text>
          <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{`${t("install.target")}: ${preview.target_path || preview.target_name}`}</Text>
          {preview.target_actions.map((action) => (
            <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
              {`${action.action} · ${action.target}`}
            </Text>
          ))}
          {preview.selection_required ? (
            <Text style={{ color: toneColor(skin(), "warn", mode()), fontSize: 11 }}>
              {t("install.selectionRequired")}
            </Text>
          ) : null}
        </View>
      ) : null}
      {error ? <Text style={{ color: toneColor(skin(), "error", mode()), fontSize: 12 }}>{error}</Text> : null}
      <View style={{ flexDirection: "row", justifyContent: "flex-end", gap: 8 }}>
        <View
          role="button"
          accessibilityLabel={t("common.cancel")}
          onPress={() => closeInstallFlow()}
          style={{
            paddingHorizontal: 14, paddingVertical: 7,
            borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"),
            borderRadius: skinStyle(skin()).radius,
          }}
        >
          <Text style={{ color: token("muted-foreground"), fontSize: 13 }}>{t("common.cancel")}</Text>
        </View>
        <View
          testID="install-primary"
          role="button"
          accessibilityLabel={primaryLabel}
          onPress={() => {
            if (!installPreview()?.can_apply) void runInstallPreview();
            else void runInstallApply();
          }}
          style={{
            paddingHorizontal: 14, paddingVertical: 7,
            backgroundColor: token("primary"),
            borderRadius: skinStyle(skin()).radius,
          }}
        >
          <Text style={{ color: token("primary-foreground"), fontSize: 13, fontWeight: "600" }}>{primaryLabel}</Text>
        </View>
      </View>
    </View>,
  );
}

function renderConfirmModal() {
  const state = confirmState();
  if (!state) return null;
  return sheet(
    <View style={{ gap: 12 }}>
      <Text style={{ color: token("foreground"), fontSize: 15, fontWeight: "650" }}>{state.title}</Text>
      <Text class="text-muted-foreground" style={{ fontSize: 13 }}>{state.body}</Text>
      <View style={{ flexDirection: "row", justifyContent: "flex-end", gap: 8 }}>
        <View
          role="button"
          accessibilityLabel={t("common.cancel")}
          onPress={() => confirmState.set(null)}
          style={{ paddingHorizontal: 14, paddingVertical: 7, borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius }}
        >
          <Text style={{ color: token("muted-foreground"), fontSize: 13 }}>{t("common.cancel")}</Text>
        </View>
        <View
          role="button"
          accessibilityLabel={state.confirmLabel}
          onPress={() => void settleConfirm()}
          style={{
            paddingHorizontal: 14, paddingVertical: 7,
            backgroundColor: state.danger ? toneColor(skin(), "error", mode()) : token("primary"),
            borderRadius: skinStyle(skin()).radius,
          }}
        >
          <Text style={{ color: token("primary-foreground"), fontSize: 13, fontWeight: "600" }}>
            {confirmBusy() ? t("common.loading") : state.confirmLabel}
          </Text>
        </View>
      </View>
    </View>,
  );
}

function renderUpdateModal() {
  const state = updatePreviewState();
  if (!state) return null;
  const preview = state.preview;
  return sheet(
    <View style={{ gap: 12 }}>
      <Text style={{ color: token("foreground"), fontSize: 15, fontWeight: "650" }}>
        {t("updatePreview.title")}
      </Text>
      <Text style={{ color: preview.canApply ? token("foreground") : toneColor(skin(), "warn", mode()), fontSize: 12 }}>
        {preview.blockedReason || `${preview.installedRef} → ${preview.latestRef}`}
      </Text>
      <View style={{ gap: 2 }}>
        {preview.impacts.map((impact) => (
          <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
            {`${impact.assistant} · ${impact.scope}${impact.projectPath ? ` · ${impact.projectPath}` : ""}`}
          </Text>
        ))}
        {preview.files.slice(0, 12).map((file) => (
          <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
            {`${file.kind} · ${file.path}`}
          </Text>
        ))}
        {preview.files.length === 0 ? (
          <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{t("updatePreview.noFiles")}</Text>
        ) : null}
        {preview.omittedFiles > 0 ? (
          <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
            {t("updatePreview.omitted", { count: preview.omittedFiles })}
          </Text>
        ) : null}
      </View>
      <View style={{ flexDirection: "row", justifyContent: "flex-end", gap: 8 }}>
        <View
          role="button"
          accessibilityLabel={t("common.cancel")}
          onPress={() => updatePreviewState.set(null)}
          style={{ paddingHorizontal: 14, paddingVertical: 7, borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius }}
        >
          <Text style={{ color: token("muted-foreground"), fontSize: 13 }}>{t("common.cancel")}</Text>
        </View>
        <View
          role="button"
          accessibilityLabel={t("updatePreview.confirm")}
          onPress={() => void applyUpdate()}
          style={{ paddingHorizontal: 14, paddingVertical: 7, backgroundColor: token("primary"), borderRadius: skinStyle(skin()).radius }}
        >
          <Text style={{ color: token("primary-foreground"), fontSize: 13, fontWeight: "600" }}>
            {updateApplying() ? t("common.loading") : t("updatePreview.confirm")}
          </Text>
        </View>
      </View>
    </View>,
  );
}

function renderAdoptModal() {
  if (!adoptOpen()) return null;
  const preview = adoptPreview();
  return sheet(
    <View style={{ gap: 12 }}>
      <Text style={{ color: token("foreground"), fontSize: 15, fontWeight: "650" }}>{t("adoption.title")}</Text>
      <View style={{ gap: 4 }}>
        <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{t("install.local")}</Text>
        <Input
          value={adoptPath()}
          onChange={({ value }: { value: string }) => { adoptPath.set(value); adoptPreview.set(null); }}
          style={{
            backgroundColor: token("background"), color: token("foreground"),
            borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"),
            borderRadius: skinStyle(skin()).radius, paddingHorizontal: 10, paddingVertical: 7, fontSize: 12,
          }}
        />
      </View>
      <View style={{ gap: 4 }}>
        <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{t("install.assistant")}</Text>
        <Input
          value={adoptAssistant()}
          onChange={({ value }: { value: string }) => { adoptAssistant.set(value); adoptPreview.set(null); }}
          placeholder="Claude Code"
          style={{
            backgroundColor: token("background"), color: token("foreground"),
            borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"),
            borderRadius: skinStyle(skin()).radius, paddingHorizontal: 10, paddingVertical: 7, fontSize: 12,
          }}
        />
      </View>
      {preview ? (
        <Text style={{ color: preview.can_apply ? toneColor(skin(), "success", mode()) : toneColor(skin(), "error", mode()), fontSize: 12 }}>
          {preview.message}
        </Text>
      ) : null}
      {adoptError() ? <Text style={{ color: toneColor(skin(), "error", mode()), fontSize: 12 }}>{adoptError()}</Text> : null}
      <View style={{ flexDirection: "row", justifyContent: "flex-end", gap: 8 }}>
        <View role="button" accessibilityLabel={t("common.cancel")} onPress={() => adoptOpen.set(false)} style={{ paddingHorizontal: 14, paddingVertical: 7, borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius }}>
          <Text style={{ color: token("muted-foreground"), fontSize: 13 }}>{t("common.cancel")}</Text>
        </View>
        <View
          role="button"
          accessibilityLabel={t("adoption.action")}
          onPress={() => (preview?.can_apply ? void runAdoptApply() : void runAdoptPreview())}
          style={{ paddingHorizontal: 14, paddingVertical: 7, backgroundColor: token("primary"), borderRadius: skinStyle(skin()).radius }}
        >
          <Text style={{ color: token("primary-foreground"), fontSize: 13, fontWeight: "600" }}>
            {adoptApplying() ? t("common.loading") : preview?.can_apply ? t("adoption.action") : adoptPreviewing() ? t("common.loading") : t("install.action.analyze")}
          </Text>
        </View>
      </View>
    </View>,
  );
}

function renderTagManagerModal() {
  if (!tagManagerOpen()) return null;
  return sheet(
    <View style={{ gap: 12 }}>
      <Text style={{ color: token("foreground"), fontSize: 15, fontWeight: "650" }}>{t("tags.manageTitle")}</Text>
      <View style={{ flexDirection: "row", gap: 8, alignItems: "center" }}>
        <Input
          value={tagNameDraft()}
          onChange={({ value }: { value: string }) => tagNameDraft.set(value)}
          placeholder={t("settings.tags.name")}
          style={{ flex: 1, backgroundColor: token("background"), color: token("foreground"), borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius, paddingHorizontal: 10, paddingVertical: 7, fontSize: 12 }}
        />
        <View style={{ flexDirection: "row", gap: 4 }}>
          {TAG_COLORS.map((color) => (
            <View
              role="button"
              accessibilityLabel={color}
              onPress={() => tagColorDraft.set(color)}
              style={{ width: 16, height: 16, borderRadius: 8, backgroundColor: color, borderWidth: tagColorDraft() === color ? 2 : 0, borderColor: token("foreground") }}
            />
          ))}
        </View>
        <View role="button" accessibilityLabel={t("settings.tags.add")} onPress={() => void createTag()} style={{ paddingHorizontal: 12, paddingVertical: 6, backgroundColor: token("primary"), borderRadius: skinStyle(skin()).radius }}>
          <Text style={{ color: token("primary-foreground"), fontSize: 12, fontWeight: "600" }}>{tagBusy() ? t("common.loading") : t("settings.tags.add")}</Text>
        </View>
      </View>
      <View style={{ gap: 4 }}>
        {tags().map((tag: Record<string, any>) => (
          <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between", paddingHorizontal: 8, paddingVertical: 5 }}>
            <View style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
              <View style={{ width: 10, height: 10, borderRadius: 5, backgroundColor: String(tag.color || token("border")) }} />
              <Text style={{ color: token("foreground"), fontSize: 12 }}>{tag.name}</Text>
            </View>
            <Text role="button" accessibilityLabel={t("tags.delete")} onPress={() => deleteTagConfirm(String(tag.id), String(tag.name))} style={{ color: toneColor(skin(), "error", mode()), fontSize: 12 }}>
              {t("tags.delete")}
            </Text>
          </View>
        ))}
        {tags().length === 0 ? <Text class="text-muted-foreground" style={{ fontSize: 12 }}>{t("tags.empty")}</Text> : null}
      </View>
      <View style={{ flexDirection: "row", justifyContent: "flex-end" }}>
        <View role="button" accessibilityLabel={t("common.close")} onPress={() => tagManagerOpen.set(false)} style={{ paddingHorizontal: 14, paddingVertical: 7, borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius }}>
          <Text style={{ color: token("muted-foreground"), fontSize: 13 }}>{t("common.close")}</Text>
        </View>
      </View>
    </View>,
  );
}

function renderScenarioCreateModal() {
  if (!scenarioCreateOpen()) return null;
  return sheet(
    <View style={{ gap: 12 }}>
      <Text style={{ color: token("foreground"), fontSize: 15, fontWeight: "650" }}>{t("scenarios.editor")}</Text>
      <Input
        value={scenarioNameDraft()}
        onChange={({ value }: { value: string }) => scenarioNameDraft.set(value)}
        placeholder={t("scenarios.namePlaceholder")}
        style={{ backgroundColor: token("background"), color: token("foreground"), borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius, paddingHorizontal: 10, paddingVertical: 7, fontSize: 12 }}
      />
      <Input
        value={scenarioDescDraft()}
        onChange={({ value }: { value: string }) => scenarioDescDraft.set(value)}
        placeholder={t("scenarios.descriptionPlaceholder")}
        style={{ backgroundColor: token("background"), color: token("foreground"), borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius, paddingHorizontal: 10, paddingVertical: 7, fontSize: 12 }}
      />
      <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
        {t("scenarios.selectedCount", { count: scenarioSelected().length })}
      </Text>
      <View style={{ flexDirection: "row", justifyContent: "flex-end", gap: 8 }}>
        <View role="button" accessibilityLabel={t("common.cancel")} onPress={() => scenarioCreateOpen.set(false)} style={{ paddingHorizontal: 14, paddingVertical: 7, borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius }}>
          <Text style={{ color: token("muted-foreground"), fontSize: 13 }}>{t("common.cancel")}</Text>
        </View>
        <View
          role="button"
          accessibilityLabel={t("scenarios.save")}
          onPress={() => void createScenarioNow()}
          style={{ paddingHorizontal: 14, paddingVertical: 7, backgroundColor: token("primary"), borderRadius: skinStyle(skin()).radius }}
        >
          <Text style={{ color: token("primary-foreground"), fontSize: 13, fontWeight: "600" }}>
            {scenarioBusy() ? t("common.loading") : t("scenarios.save")}
          </Text>
        </View>
      </View>
    </View>,
  );
}

function renderMarketModal() {
  if (!marketOpen()) return null;
  return sheet(
    <View style={{ gap: 12 }}>
      <Text style={{ color: token("foreground"), fontSize: 15, fontWeight: "650" }}>{t("market.title")}</Text>
      <View style={{ flexDirection: "row", gap: 8 }}>
        <Input
          value={marketQuery()}
          onChange={({ value }: { value: string }) => marketQuery.set(value)}
          placeholder={t("market.placeholder")}
          style={{ flex: 1, backgroundColor: token("background"), color: token("foreground"), borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius, paddingHorizontal: 10, paddingVertical: 7, fontSize: 12 }}
        />
        <View role="button" accessibilityLabel={t("common.search")} onPress={() => void runMarketSearch()} style={{ paddingHorizontal: 14, paddingVertical: 7, backgroundColor: token("primary"), borderRadius: skinStyle(skin()).radius }}>
          <Text style={{ color: token("primary-foreground"), fontSize: 12, fontWeight: "600" }}>{marketLoading() ? t("common.loading") : t("common.search")}</Text>
        </View>
      </View>
      {marketError() ? <Text style={{ color: toneColor(skin(), "error", mode()), fontSize: 12 }}>{marketError()}</Text> : null}
      <View style={{ gap: 6 }}>
        {marketItems().map((item) => (
          <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between", gap: 10 }}>
            <View style={{ flex: 1, gap: 2 }}>
              <Text style={{ color: token("foreground"), fontSize: 13, fontWeight: "600" }}>{String(item.name ?? item.skillId ?? "")}</Text>
              {item.description ? <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{String(item.description)}</Text> : null}
            </View>
            <Text
              role="button"
              accessibilityLabel={t("common.install")}
              onPress={() => installMarketItem(item)}
              style={{ color: token("primary"), fontSize: 12, fontWeight: "650", paddingHorizontal: 10, paddingVertical: 5, borderWidth: 1, borderColor: token("primary"), borderRadius: skinStyle(skin()).radius }}
            >
              {t("common.install")}
            </Text>
          </View>
        ))}
        {marketItems().length === 0 && !marketLoading() ? (
          <Text class="text-muted-foreground" style={{ fontSize: 12 }}>{t("market.empty")}</Text>
        ) : null}
      </View>
      <View style={{ flexDirection: "row", justifyContent: "flex-end" }}>
        <View role="button" accessibilityLabel={t("common.close")} onPress={() => marketOpen.set(false)} style={{ paddingHorizontal: 14, paddingVertical: 7, borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius }}>
          <Text style={{ color: token("muted-foreground"), fontSize: 13 }}>{t("common.close")}</Text>
        </View>
      </View>
    </View>,
  );
}

function renderTagEditorModal() {
  if (!tagEditorOpen()) return null;
  return sheet(
    <View style={{ gap: 12 }}>
      <Text style={{ color: token("foreground"), fontSize: 15, fontWeight: "650" }}>{t("tags.edit")}</Text>
      <Text class="text-muted-foreground" style={{ fontSize: 12 }}>
        {t("skills.selected", { count: tagEditorSelection().length })}
      </Text>
      <View style={{ gap: 6 }}>
        {tags().map((tag: Record<string, any>) => (
          <View style={{ flexDirection: "row", alignItems: "center", justifyContent: "space-between" }}>
            <View style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
              <View style={{ width: 10, height: 10, borderRadius: 5, backgroundColor: String(tag.color || token("border")) }} />
              <Text style={{ color: token("foreground"), fontSize: 12 }}>{tag.name}</Text>
            </View>
            <View style={{ flexDirection: "row", gap: 8 }}>
              <Text
                role="button"
                accessibilityLabel={t("skills.addTags")}
                onPress={() => void applyTagsToSelection(String(tag.name), false)}
                style={{ color: token("primary"), fontSize: 12, fontWeight: "600" }}
              >
                {tagEditorBusy() ? "…" : t("skills.addTags")}
              </Text>
              <Text
                role="button"
                accessibilityLabel={t("skills.removeAction")}
                onPress={() => void applyTagsToSelection(String(tag.name), true)}
                style={{ color: toneColor(skin(), "error", mode()), fontSize: 12, fontWeight: "600" }}
              >
                {t("skills.removeAction")}
              </Text>
            </View>
          </View>
        ))}
        {tags().length === 0 ? <Text class="text-muted-foreground" style={{ fontSize: 12 }}>{t("tags.empty")}</Text> : null}
      </View>
      <View style={{ flexDirection: "row", justifyContent: "flex-end" }}>
        <View role="button" accessibilityLabel={t("common.close")} onPress={() => tagEditorOpen.set(false)} style={{ paddingHorizontal: 14, paddingVertical: 7, borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius }}>
          <Text style={{ color: token("muted-foreground"), fontSize: 13 }}>{t("common.close")}</Text>
        </View>
      </View>
    </View>,
  );
}

function renderTemplateModal() {
  if (!templateOpen()) return null;
  const errors = templateErrors();
  return sheet(
    <View style={{ gap: 12 }}>
      <Text style={{ color: token("foreground"), fontSize: 15, fontWeight: "650" }}>{t("create.title")}</Text>
      <View style={{ gap: 4 }}>
        <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{t("create.name")}</Text>
        <Input
          value={templateNameDraft()}
          onChange={({ value }: { value: string }) => templateNameDraft.set(value)}
          placeholder="my-skill"
          style={{ backgroundColor: token("background"), color: token("foreground"), borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius, paddingHorizontal: 10, paddingVertical: 7, fontSize: 12 }}
        />
      </View>
      <View style={{ gap: 4 }}>
        <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{t("common.details")}</Text>
        <Input
          value={templateDescDraft()}
          onChange={({ value }: { value: string }) => templateDescDraft.set(value)}
          placeholder={t("create.descriptionHint")}
          style={{ backgroundColor: token("background"), color: token("foreground"), borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius, paddingHorizontal: 10, paddingVertical: 7, fontSize: 12 }}
        />
      </View>
      {errors.length > 0 ? (
        <View style={{ gap: 2 }}>
          {errors.map((error) => (
            <Text style={{ color: toneColor(skin(), "error", mode()), fontSize: 11 }}>{error}</Text>
          ))}
        </View>
      ) : null}
      <View style={{ flexDirection: "row", justifyContent: "flex-end", gap: 8 }}>
        <View role="button" accessibilityLabel={t("common.cancel")} onPress={() => templateOpen.set(false)} style={{ paddingHorizontal: 14, paddingVertical: 7, borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius }}>
          <Text style={{ color: token("muted-foreground"), fontSize: 13 }}>{t("common.cancel")}</Text>
        </View>
        <View
          role="button"
          accessibilityLabel={t("create.confirm")}
          onPress={() => void createTemplateSkill()}
          style={{ paddingHorizontal: 14, paddingVertical: 7, backgroundColor: token("primary"), borderRadius: skinStyle(skin()).radius }}
        >
          <Text style={{ color: token("primary-foreground"), fontSize: 13, fontWeight: "600" }}>
            {templateBusy() ? t("common.loading") : t("create.confirm")}
          </Text>
        </View>
      </View>
    </View>,
  );
}

function renderRollbackModal() {
  const state = rollbackState();
  if (!state) return null;
  const preview = state.preview;
  return sheet(
    <View style={{ gap: 12 }}>
      <Text style={{ color: token("foreground"), fontSize: 15, fontWeight: "650" }}>{t("rollbackPreview.title")}</Text>
      <Text style={{ color: preview.canApply ? token("foreground") : toneColor(skin(), "warn", mode()), fontSize: 12 }}>
        {preview.blockedReason || `${preview.installedRef} → ${preview.latestRef}`}
      </Text>
      <View style={{ gap: 2 }}>
        {preview.impacts.map((impact) => (
          <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
            {`${impact.assistant} · ${impact.scope}${impact.projectPath ? ` · ${impact.projectPath}` : ""}`}
          </Text>
        ))}
        {preview.files.slice(0, 10).map((file) => (
          <Text class="text-muted-foreground" style={{ fontSize: 11 }}>
            {`${file.kind} · ${file.path}`}
          </Text>
        ))}
      </View>
      <View style={{ flexDirection: "row", justifyContent: "flex-end", gap: 8 }}>
        <View role="button" accessibilityLabel={t("common.cancel")} onPress={() => rollbackState.set(null)} style={{ paddingHorizontal: 14, paddingVertical: 7, borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius }}>
          <Text style={{ color: token("muted-foreground"), fontSize: 13 }}>{t("common.cancel")}</Text>
        </View>
        <View
          role="button"
          accessibilityLabel={t("rollbackPreview.confirm")}
          onPress={() => void applyRollback()}
          style={{ paddingHorizontal: 14, paddingVertical: 7, backgroundColor: toneColor(skin(), "warn", mode()), borderRadius: skinStyle(skin()).radius }}
        >
          <Text style={{ color: token("primary-foreground"), fontSize: 13, fontWeight: "600" }}>
            {rollbackApplying() ? t("common.loading") : t("rollbackPreview.confirm")}
          </Text>
        </View>
      </View>
    </View>,
  );
}

function renderDriftModal() {
  const state = driftState();
  if (!state) return null;
  return sheet(
    <View style={{ gap: 12 }}>
      <Text style={{ color: token("foreground"), fontSize: 15, fontWeight: "650" }}>{t("drift.title")}</Text>
      <Text style={{ color: state.preview.can_apply ? token("foreground") : toneColor(skin(), "warn", mode()), fontSize: 12 }}>
        {state.preview.message}
      </Text>
      <View style={{ gap: 2 }}>
        <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{`${t("drift.baseline")}: ${state.source}`}</Text>
        {state.targets.map((target) => (
          <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{`${t("drift.targets")}: ${target}`}</Text>
        ))}
        {(state.preview.changed_files ?? []).slice(0, 10).map((file) => (
          <Text class="text-muted-foreground" style={{ fontSize: 11 }}>{`${file.kind} · ${file.path}`}</Text>
        ))}
      </View>
      <View style={{ flexDirection: "row", justifyContent: "flex-end", gap: 8 }}>
        <View role="button" accessibilityLabel={t("common.cancel")} onPress={() => driftState.set(null)} style={{ paddingHorizontal: 14, paddingVertical: 7, borderWidth: skinStyle(skin()).borderWidth, borderColor: token("border"), borderRadius: skinStyle(skin()).radius }}>
          <Text style={{ color: token("muted-foreground"), fontSize: 13 }}>{t("common.cancel")}</Text>
        </View>
        <View
          role="button"
          accessibilityLabel={t("drift.apply")}
          onPress={() => void applyDriftSync()}
          style={{ paddingHorizontal: 14, paddingVertical: 7, backgroundColor: token("primary"), borderRadius: skinStyle(skin()).radius }}
        >
          <Text style={{ color: token("primary-foreground"), fontSize: 13, fontWeight: "600" }}>
            {driftApplying() ? t("common.loading") : t("drift.apply")}
          </Text>
        </View>
      </View>
    </View>,
  );
}

function renderToastNode(currentToast: { text: string; tone: "info" | "error" }) {
  return (
    <View
      accessibilityLabel={currentToast.text}
      style={{
        position: "absolute",
        bottom: 64,
        left: 0, right: 0,
        alignItems: "center",
      }}
    >
      <View
        style={{
          backgroundColor: token("card"),
          borderWidth: skinStyle(skin()).borderWidth,
          borderColor: currentToast.tone === "error" ? toneColor(skin(), "error", mode()) : token("border"),
          borderRadius: skinStyle(skin()).radius,
          paddingHorizontal: 14,
          paddingVertical: 8,
        }}
      >
        <Text style={{ color: token("foreground"), fontSize: 12 }}>{currentToast.text}</Text>
      </View>
    </View>
  );
}

function renderUndoNode(undo: { receipt: Record<string, any>; timer: unknown }) {
  return (
    <View
      style={{
        position: "absolute",
        bottom: 18,
        left: 0, right: 0,
        alignItems: "center",
      }}
    >
      <View
        style={{
          flexDirection: "row",
          alignItems: "center",
          gap: 12,
          backgroundColor: token("card"),
          borderWidth: skinStyle(skin()).borderWidth,
          borderColor: token("border"),
          borderRadius: skinStyle(skin()).radius,
          paddingHorizontal: 14,
          paddingVertical: 8,
        }}
      >
        <Text style={{ color: token("foreground"), fontSize: 12 }}>
          {t("trash.done", { name: undo.receipt.name || undo.receipt.originalPath })}
        </Text>
        <Text
          role="button"
          accessibilityLabel={t("trash.undo")}
          onPress={() => void undoTrash()}
          style={{ color: token("primary"), fontSize: 12, fontWeight: "650" }}
        >
          {t("trash.undo")}
        </Text>
      </View>
    </View>
  );
}

// 注意:NSH 组件函数体是一次性 setup——所有 signal 条件必须放在
// JSX 表达式里;且不要包全屏容器(空态会拦截点击),各浮层自带定位。
export function Overlays() {
  return (
    <>
      {toast() ? renderToastNode(toast()!) : null}
      {undoBar() ? renderUndoNode(undoBar()!) : null}
      {renderInstallModal()}
      {renderConfirmModal()}
      {renderUpdateModal()}
      {renderAdoptModal()}
      {renderTagManagerModal()}
      {renderScenarioCreateModal()}
      {renderMarketModal()}
      {renderTagEditorModal()}
      {renderDriftModal()}
      {renderTemplateModal()}
      {renderRollbackModal()}
    </>
  );
}
