// 连续性过渡的共享机制：不引入第三方依赖，用「测量 → 变更 → 测量 → transform 反向过渡」的 FLIP
// 配合 Web Animations API 执行。所有函数对不支持 animate 的环境（含测试 jsdom）静默降级为直接更新。

export const MOTION = Object.freeze({
  // 展开与收起用快起慢收；同屏内部位移用 ease-in-out。
  expand: "cubic-bezier(.32, .72, 0, 1)",
  move: "ease-in-out",
  // 桌面端时长取手机端的三分之二：全屏展开、菜单抽屉、胶囊移动三档。
  expandMs: 340,
  menuMs: 260,
  indicatorMs: 280,
  flipMs: 220,
  staggerMs: 25,
  maxStagger: 8,
  // 减弱动态效果时只保留淡入淡出。
  fadeMs: 150,
});

export function prefersReducedMotion(doc = globalThis.document) {
  try {
    return Boolean(doc?.defaultView?.matchMedia?.("(prefers-reduced-motion: reduce)").matches);
  } catch {
    return false;
  }
}

export const canAnimate = (element) => typeof element?.animate === "function";

export function animateElement(element, keyframes, options) {
  if (!canAnimate(element)) return null;
  try {
    return element.animate(keyframes, options);
  } catch {
    return null;
  }
}

export function rectOf(element) {
  const rect = element.getBoundingClientRect();
  return { left: rect.left, top: rect.top, width: rect.width, height: rect.height };
}

// 容器相对坐标：列表滚动、页面滚动都不会让记录的位置失效。
function relativeRect(element, container) {
  const rect = rectOf(element);
  if (!container) return rect;
  const base = rectOf(container);
  return { left: rect.left - base.left, top: rect.top - base.top, width: rect.width, height: rect.height };
}

const hasArea = (rect) => Boolean(rect) && rect.width > 0 && rect.height > 0;

// FLIP 的反向变换：元素已经落在 to，这个 transform 让它先呈现为 from 的位置与尺寸。
// 只用平移与缩放；终点尺寸为零时不产生缩放。
export function placementTransform(from, to) {
  const sx = to.width > 0 ? from.width / to.width : 1;
  const sy = to.height > 0 ? from.height / to.height : 1;
  return { x: from.left - to.left, y: from.top - to.top, sx, sy };
}

const isIdentity = ({ x, y, sx, sy }) => !x && !y && sx === 1 && sy === 1;
const px = (value) => Math.round(value * 100) / 100;

// 统一生成只用平移与缩放的 transform；保留两位小数，避免测量噪声产生冗长的小数。
export function transformStyle({ x, y, sx, sy }) {
  return `translate(${px(x)}px, ${px(y)}px) scale(${px(sx)}, ${px(sy)})`;
}

// 中途接管：读取元素当前的 transform 矩阵作为新动画的起点，避免跳回动画首帧。
export function currentTransform(element) {
  try {
    const value = globalThis.getComputedStyle?.(element)?.transform;
    return value && value !== "none" ? value : "none";
  } catch {
    return "none";
  }
}

function flipKeyframes(from, to) {
  return [
    { transform: transformStyle(placementTransform(from, to)), transformOrigin: "top left" },
    { transform: "none", transformOrigin: "top left" },
  ];
}

// 运动元素在移动期间层级高于相邻元素，落位后恢复原层级。
function raise(element) {
  const previous = element.style.zIndex;
  element.style.zIndex = "3";
  return () => { element.style.zIndex = previous; };
}

function playFlip(element, from, to, { duration, easing, delay = 0 }) {
  if (!hasArea(from) || !hasArea(to)) return null;
  if (isIdentity(placementTransform(from, to))) return null;
  const restore = raise(element);
  const animation = animateElement(element, flipKeyframes(from, to), { duration, easing, delay });
  if (!animation) {
    restore();
    return null;
  }
  animation.finished.catch(() => {}).finally(restore);
  return animation;
}

export function fade(element, { duration = MOTION.fadeMs, delay = 0, easing = "ease" } = {}) {
  return animateElement(element, [{ opacity: 0 }, { opacity: 1 }], { duration, delay, easing });
}

// 规范：仅在终点存在的内容在位移完成 45%–55% 后淡入。
export function enterAfterMove(element, totalMs, { distance = 0 } = {}) {
  if (!element) return null;
  if (prefersReducedMotion()) return fade(element, { duration: MOTION.fadeMs });
  const delay = totalMs * 0.5;
  const frames = distance
    ? [{ opacity: 0, transform: `translateY(${distance}px)` }, { opacity: 1, transform: "none" }]
    : [{ opacity: 0 }, { opacity: 1 }];
  return animateElement(element, frames, { duration: Math.max(80, totalMs - delay), delay, easing: MOTION.expand, fill: "backwards" });
}

// 仅在起点存在的元素已被框架卸载：留一份不可交互的副本在原位，在前 30% 内淡出。
function exitGhost(element, rect, container, duration) {
  if (!container.isConnected) return;
  const ghost = element.cloneNode(true);
  ghost.removeAttribute("data-flip-id");
  ghost.querySelectorAll("[data-flip-id]").forEach((node) => node.removeAttribute("data-flip-id"));
  ghost.setAttribute("aria-hidden", "true");
  ghost.setAttribute("inert", "");
  Object.assign(ghost.style, {
    position: "absolute",
    left: `${rect.left}px`,
    top: `${rect.top}px`,
    width: `${rect.width}px`,
    height: `${rect.height}px`,
    margin: "0",
    boxSizing: "border-box",
    pointerEvents: "none",
    zIndex: "2",
    transformOrigin: "top left",
  });
  container.appendChild(ghost);
  const remove = () => { if (ghost.isConnected) ghost.remove(); };
  const animation = animateElement(ghost, [{ opacity: 1 }, { opacity: 0 }], { duration: duration * 0.3, easing: "ease", fill: "forwards" });
  if (animation) animation.finished.catch(remove).then(remove);
  else remove();
}

/**
 * 列表 FLIP：在容器的每次提交后调用 update()。
 * 以上一次提交记录的矩形为起点，把同一个元素（按 data-flip-id 匹配）用 transform 过渡到新坐标；
 * 新出现的元素在位移过半后淡入，消失的元素在原位淡出。筛选、搜索、排序与增删共用这一条路径。
 */
export function createFlipTracker() {
  let last = null;
  let lastSize = null;
  return {
    update(container, { duration = MOTION.flipMs, easing = MOTION.move, stagger = MOTION.staggerMs } = {}) {
      const current = new Map();
      const previous = last;
      last = current;
      if (!container) {
        lastSize = null;
        return;
      }
      // 容器尺寸变化（窗口缩放、断点切换、面板开合）属于静态重排：只重建基线，不播动画。
      const size = { width: container.clientWidth, height: container.clientHeight };
      const resized = Boolean(lastSize) && (lastSize.width !== size.width || lastSize.height !== size.height);
      lastSize = size;
      const reduced = prefersReducedMotion();
      const elements = container.querySelectorAll("[data-flip-id]");
      let index = 0;
      elements.forEach((element) => {
        const rect = relativeRect(element, container);
        // 被隐藏的行（如窄屏切到详情）量不到尺寸，不参与过渡。
        if (!hasArea(rect)) return;
        const id = element.dataset.flipId;
        current.set(id, { element, rect });
        const before = previous?.get(id);
        if (!before || before.element !== element) {
          // 首次提交不播动画；之后新出现的行淡入。
          if (previous && !resized) enterAfterMove(element, duration, { distance: 4 });
          return;
        }
        if (resized) return;
        if (isIdentity(placementTransform(before.rect, rect))) return;
        if (reduced) return;
        playFlip(element, before.rect, rect, { duration, easing, delay: Math.min(index, MOTION.maxStagger) * stagger });
        index += 1;
      });
      if (previous && !reduced && !resized) {
        for (const [id, { element, rect }] of previous) {
          if (!current.has(id)) exitGhost(element, rect, container, duration);
        }
      }
      // 有行却全都量不到尺寸说明列表整体被隐藏：再次显示时按首次提交处理，不把每一行当成新出现。
      if (current.size === 0 && elements.length > 0) last = null;
    },
    reset() { last = null; lastSize = null; },
  };
}

/**
 * 共享指示条（选中胶囊、筛选底色）：容器里只有一个绝对定位元素。
 * place() 直接把它摆到目标项；move() 先读当前视觉矩形（含进行中的 transform），
 * 落位后用 transform 反向回到该矩形再动画归零——中途再次切换时从当前帧接管。
 */
export function createIndicator() {
  let running = null;
  const apply = (indicator, rect) => {
    indicator.style.left = `${rect.left}px`;
    indicator.style.top = `${rect.top}px`;
    indicator.style.width = `${rect.width}px`;
    indicator.style.height = `${rect.height}px`;
  };
  const baseOf = (indicator) => {
    const container = indicator.offsetParent || indicator.parentElement;
    return container && hasArea(rectOf(container)) ? rectOf(container) : { left: 0, top: 0 };
  };
  // 指示条可比目标项更宽、更矮或内缩（经典台账的索引签、底部导航的横条），
  // 由皮肤与断点通过 --indicator-* 变量声明。
  const geometry = (indicator, target) => {
    let computed = {};
    try {
      computed = globalThis.getComputedStyle?.(indicator) || {};
    } catch {
      computed = {};
    }
    const read = (name) => {
      const inline = Number.parseFloat(indicator.style?.getPropertyValue?.(name));
      const cascaded = Number.parseFloat(computed.getPropertyValue?.(name));
      return Number.isFinite(inline) ? inline : (Number.isFinite(cascaded) ? cascaded : 0);
    };
    const rect = rectOf(target);
    const insetX = read("--indicator-inset-x");
    const offsetY = read("--indicator-offset-y");
    const height = read("--indicator-height");
    return {
      left: rect.left + insetX,
      top: rect.top + offsetY,
      width: rect.width - insetX * 2 + read("--indicator-extend"),
      height: height || rect.height,
    };
  };
  const stop = () => {
    running?.cancel();
    running = null;
  };
  // 直接落位，不播动画：首次、减弱动态效果、尺寸变化时使用。
  const place = (indicator, target) => {
    stop();
    if (!indicator || !target) return null;
    const base = baseOf(indicator);
    const to = geometry(indicator, target);
    indicator.style.transform = "";
    apply(indicator, { left: to.left - base.left, top: to.top - base.top, width: to.width, height: to.height });
    return to;
  };
  return {
    place,
    // 目标项尺寸变化（计数增减、入口增减）时校正落位；与当前落位一致时不动，不打断进行中的动画。
    sync(indicator, target) {
      if (!indicator || !target) return;
      if (!indicator.style.width) {
        place(indicator, target);
        return;
      }
      const to = geometry(indicator, target);
      const base = baseOf(indicator);
      const box = {
        left: Number.parseFloat(indicator.style.left) + base.left,
        top: Number.parseFloat(indicator.style.top) + base.top,
        width: Number.parseFloat(indicator.style.width),
        height: Number.parseFloat(indicator.style.height),
      };
      if (Object.keys(box).some((key) => Math.abs(box[key] - to[key]) > 0.5)) place(indicator, target);
    },
    move(indicator, target, { duration = MOTION.indicatorMs } = {}) {
      if (!indicator || !target) return;
      const visual = rectOf(indicator);
      const placed = Boolean(indicator.style.width);
      const to = place(indicator, target);
      if (!placed || !hasArea(visual) || !hasArea(to) || prefersReducedMotion() || !canAnimate(indicator)) return;
      const offset = placementTransform(visual, to);
      if (isIdentity(offset)) return;
      const dx = offset.x;
      const dy = offset.y;
      const scaleX = offset.sx;
      const scaleY = offset.sy;
      // 前缘先走：origin 固定在后缘。中途（55%）前缘已抵达或接近目标，后缘只走了约 40%，
      // 移动轴上随之伸展（封顶 1.6 倍），垂直轴压缩到约 85%，到达后恢复落位。
      const horizontal = Math.abs(dx) >= Math.abs(dy);
      const origin = `${dx < 0 ? "left" : "right"} ${dy < 0 ? "top" : "bottom"}`;
      const back = 0.4;
      const stretchX = Math.min(1.6, 1 + Math.abs(dx) * (1 - back) / to.width);
      const stretchY = Math.min(1.6, 1 + Math.abs(dy) * (1 - back) / to.height);
      const midScaleX = px(horizontal ? stretchX : 0.85);
      const midScaleY = px(horizontal ? 0.85 : stretchY);
      const start = transformStyle(offset);
      running = animateElement(indicator, [
        { transform: start, transformOrigin: origin },
        { transform: `translate(${px(dx * (1 - back))}px, ${px(dy * (1 - back))}px) scale(${midScaleX}, ${midScaleY})`, transformOrigin: origin, offset: 0.55 },
        { transform: "none", transformOrigin: origin },
      ], { duration, easing: MOTION.expand });
      const finished = running;
      if (finished) finished.finished.catch(() => {}).finally(() => { if (running === finished) running = null; });
    },
  };
}

/**
 * 跨节点延续：起点与终点不是同一个 DOM 元素（如列表行标题 → 详情栏标题）。
 * remember() 在触发时记录起点矩形；continueFrom() 在终点节点挂载后把它从起点矩形反向过渡到位。
 * 传入 base 时两端都换算成相对该容器的坐标：跨页切换时滚动位置稍后才归零，这样测量不受其影响。
 * 文字用缩放而不是复制节点做交叉淡化，符合规范「变字号的文字直接缩放」。
 */
export function createContinuity() {
  const origins = new Map();
  const take = (key) => {
    const rect = origins.get(key);
    origins.delete(key);
    return rect || null;
  };
  return {
    remember(key, element, base) {
      if (!key || !element) return;
      const rect = relativeRect(element, base);
      if (hasArea(rect)) origins.set(key, rect);
    },
    take,
    has: (key) => origins.has(key),
    continueFrom(key, element, { duration = MOTION.flipMs, easing = MOTION.expand, base } = {}) {
      const origin = take(key);
      if (!element) return null;
      if (!origin || prefersReducedMotion()) return fade(element, { duration: MOTION.fadeMs });
      return playFlip(element, origin, relativeRect(element, base), { duration, easing });
    },
  };
}

// 触发源记录：macOS 的 WebView 点击按钮不会让按钮获得焦点，document.activeElement 不可靠，
// 所以在捕获阶段记录最近一次被点击（含键盘触发的 click）的控件。
let lastTrigger = null;
let lastTriggerAt = -Infinity;
const TRIGGER_SELECTOR = "button, [role='button'], summary, a[href]";

export function trackTriggers(doc = globalThis.document) {
  if (!doc?.addEventListener || doc.__skillmateTriggers) return;
  doc.__skillmateTriggers = true;
  doc.addEventListener("click", (event) => {
    const target = event.target?.closest?.(TRIGGER_SELECTOR);
    if (!target) return;
    lastTrigger = target;
    lastTriggerAt = (globalThis.performance?.now?.() ?? Date.now());
  }, true);
}

// 只在点击后不久仍连接在文档中的控件才算数，避免把无关的旧点击当成触发源。
export function lastTriggerElement({ maxAgeMs = 1500, doc = globalThis.document } = {}) {
  if (!lastTrigger || !lastTrigger.isConnected) return null;
  const now = globalThis.performance?.now?.() ?? Date.now();
  if (now - lastTriggerAt > maxAgeMs) return null;
  if (doc && lastTrigger.ownerDocument !== doc) return null;
  return lastTrigger;
}
