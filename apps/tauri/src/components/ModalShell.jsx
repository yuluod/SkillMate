import { useEffect, useId, useLayoutEffect, useRef } from "react";
import Icon from "./Icon.jsx";
import { activateModalFocus } from "../lib/modalFocus.mjs";
import { useI18n } from "../lib/i18n.jsx";
import {
  MOTION,
  animateElement,
  canAnimate,
  currentTransform,
  lastTriggerElement,
  placementTransform,
  prefersReducedMotion,
  transformStyle,
} from "../lib/motion.mjs";

const opacityOf = (element) => {
  try {
    return globalThis.getComputedStyle?.(element)?.opacity ?? "1";
  } catch {
    return "1";
  }
};

// 弹窗自触发元素生长：挂载时从触发控件的矩形过渡到面板矩形（快起慢收），关闭时先缩回触发控件再卸载。
// 减弱动态效果、触发源不可测量或环境不支持动画时退回 CSS 的进场淡入并直接关闭。
function useModalTransition(modalRef, overlayRef) {
  const sourceRef = useRef(null);
  const closingRef = useRef(null);
  const closedRef = useRef(false);
  const recoveryTimerRef = useRef(0);
  const onCloseRef = useRef(() => {});
  const closeRef = useRef(() => {});

  // 父级拒绝关闭（如提交中）时面板不会卸载：撤回退出动画，恢复可见与可点。
  const release = () => {
    const modal = modalRef.current;
    clearTimeout(recoveryTimerRef.current);
    closingRef.current?.forEach((animation) => animation.cancel());
    closingRef.current = null;
    if (!modal) return;
    Array.from(modal.children).forEach((child) => child.getAnimations?.().forEach((animation) => animation.cancel()));
    modal.style.pointerEvents = "";
  };
  const finishClose = () => {
    if (closedRef.current) return;
    closedRef.current = true;
    onCloseRef.current();
  };

  useLayoutEffect(() => {
    const modal = modalRef.current;
    // 触发源优先取最近一次被点击（含键盘触发的 click）的控件：macOS 的 WebView 点击不给按钮焦点。
    const active = document.activeElement;
    const source = lastTriggerElement() ?? (active && active !== document.body ? active : null);
    const from = source?.getBoundingClientRect?.();
    if (!modal || !from || from.width === 0 || prefersReducedMotion() || !canAnimate(modal)) return undefined;
    const to = modal.getBoundingClientRect();
    if (to.width === 0) return undefined;
    sourceRef.current = source;
    // 面板保持不透明：由 WAAPI 接管后屏蔽 CSS 自带的淡入 + 上移进场。
    modal.style.animation = "none";
    if (overlayRef.current) overlayRef.current.style.animation = "none";
    const grow = placementTransform(from, to);
    animateElement(modal, [
      { transform: transformStyle(grow), transformOrigin: "top left" },
      { transform: "none", transformOrigin: "top left" },
    ], { duration: MOTION.expandMs, easing: MOTION.expand });
    animateElement(overlayRef.current, [{ opacity: 0 }, { opacity: 1 }], { duration: MOTION.expandMs * 0.6, easing: "ease" });
    // 其余内容在展开过半后淡入。
    Array.from(modal.children).forEach((child) => animateElement(child, [{ opacity: 0 }, { opacity: 1 }], {
      duration: MOTION.expandMs * 0.5, delay: MOTION.expandMs * 0.5, easing: "ease", fill: "backwards",
    }));
    return () => clearTimeout(recoveryTimerRef.current);
  }, []);

  closeRef.current = () => {
    const modal = modalRef.current;
    if (!modal) {
      onCloseRef.current();
      return;
    }
    if (closingRef.current) return;
    const source = sourceRef.current;
    const from = source?.getBoundingClientRect?.();
    if (!source?.isConnected || !from || from.width === 0 || prefersReducedMotion() || !canAnimate(modal)) {
      finishClose();
      return;
    }
    const to = modal.getBoundingClientRect();
    if (to.width === 0) {
      finishClose();
      return;
    }
    const exitMs = MOTION.expandMs * 0.8;
    const shrink = placementTransform(from, to);
    // 展开中途关闭时从当前帧接管，不跳回首帧。
    const start = currentTransform(modal);
    modal.getAnimations?.().forEach((animation) => animation.cancel());
    const exit = animateElement(modal, [
      { transform: start, transformOrigin: "top left" },
      { transform: transformStyle(shrink), transformOrigin: "top left" },
    ], { duration: exitMs, easing: MOTION.move, fill: "forwards" });
    if (!exit) {
      finishClose();
      return;
    }
    modal.style.pointerEvents = "none";
    const animations = [exit];
    const fadeOverlay = animateElement(overlayRef.current, [{ opacity: 1 }, { opacity: 0 }], { duration: exitMs, easing: "ease", fill: "forwards" });
    if (fadeOverlay) animations.push(fadeOverlay);
    // 仅在起点存在的内容在前 30% 内淡出；从当前不透明度出发，避免展开未完成时闪现。
    Array.from(modal.children).forEach((child) => {
      const fadeChild = animateElement(child, [{ opacity: opacityOf(child) }, { opacity: 0 }], { duration: exitMs * 0.3, easing: "ease", fill: "forwards" });
      if (fadeChild) animations.push(fadeChild);
    });
    closingRef.current = animations;
    exit.finished.catch(() => {}).finally(() => {
      finishClose();
      recoveryTimerRef.current = setTimeout(release, 48);
    });
  };

  return { closeRef, onCloseRef, sourceRef };
}

export default function ModalShell({ title, icon, className = "", onClose, children, role = "dialog", descriptionId }) {
  const { t } = useI18n();
  const titleId = useId();
  const modalRef = useRef(null);
  const overlayRef = useRef(null);
  const { closeRef, onCloseRef, sourceRef } = useModalTransition(modalRef, overlayRef);

  useEffect(() => {
    onCloseRef.current = onClose;
  }, [onClose, onCloseRef]);

  useEffect(() => {
    const modal = modalRef.current;
    if (!modal) return undefined;
    return activateModalFocus({
      document,
      modal,
      onClose: () => closeRef.current(),
    });
  }, [closeRef]);

  // 关闭后焦点退回触发元素：点击打开时按钮可能从未获得焦点，activateModalFocus 记录的上一个焦点是 body。
  // 只在没有其他弹窗、且焦点没有落到别处时才归还，避免从弹窗栈中间关闭时抢走上层弹窗的焦点。
  useEffect(() => () => {
    const source = sourceRef.current;
    const active = document.activeElement;
    if (!source?.isConnected || !source.focus || active === source) return;
    if (active && active !== document.body && active.isConnected) return;
    if (document.querySelector('[role="dialog"], [role="alertdialog"]')) return;
    source.focus({ preventScroll: true });
  }, []);

  return (
    <div className="modal-overlay" onClick={closeRef.current} ref={overlayRef}>
      <div
        ref={modalRef}
        className={`modal ${className}`.trim()}
        role={role}
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={descriptionId}
        tabIndex={-1}
        onClick={e => e.stopPropagation()}
      >
        <div className="modal-head">
          <h3 id={titleId}>{icon && <Icon name={icon} size={18} />}{title}</h3>
          <button className="modal-x" type="button" aria-label={t("common.close")} onClick={closeRef.current}>
            <Icon name="x" size={20} />
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}
