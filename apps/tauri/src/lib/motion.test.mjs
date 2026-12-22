import test from "node:test";
import assert from "node:assert/strict";

import {
  MOTION,
  createContinuity,
  createFlipTracker,
  createIndicator,
  lastTriggerElement,
  placementTransform,
  prefersReducedMotion,
  trackTriggers,
} from "./motion.mjs";

// 假元素：几何由 rect 指定，animate 只记录关键帧。
function fakeElement(rect, extra = {}) {
  return {
    dataset: {},
    style: {},
    calls: [],
    getBoundingClientRect: () => ({ left: rect.left, top: rect.top, width: rect.width, height: rect.height }),
    animate(keyframes, options) {
      const animation = { keyframes, options, finished: Promise.resolve(), cancelled: false, cancel() { this.cancelled = true; } };
      this.calls.push(animation);
      return animation;
    },
    querySelectorAll: () => [],
    ...extra,
  };
}

// 假指示条：矩形从内联样式推导（模拟布局），可被 visual 覆盖以模拟动画进行中的视觉矩形。
function fakeIndicator(parent = { getBoundingClientRect: () => ({ left: 0, top: 0, width: 400, height: 600 }) }) {
  const el = {
    style: {
      left: "", top: "", width: "", height: "", transform: "",
      getPropertyValue(name) { return el.vars[name] || ""; },
    },
    vars: {},
    calls: [],
    offsetParent: parent,
    parentElement: parent,
    visual: null,
    getBoundingClientRect() {
      if (this.visual) return this.visual;
      const base = parent?.getBoundingClientRect?.() || { left: 0, top: 0 };
      if (!this.style.width) return { left: 0, top: 0, width: 0, height: 0 };
      return {
        left: Number.parseFloat(this.style.left) + base.left,
        top: Number.parseFloat(this.style.top) + base.top,
        width: Number.parseFloat(this.style.width),
        height: Number.parseFloat(this.style.height),
      };
    },
    animate(keyframes, options) {
      const animation = { keyframes, options, finished: Promise.resolve(), cancelled: false, cancel() { this.cancelled = true; } };
      this.calls.push(animation);
      return animation;
    },
  };
  return el;
}

const target = (left, top, width, height) => ({ getBoundingClientRect: () => ({ left, top, width, height }) });

function withReducedMotion(matches, run) {
  const previous = globalThis.document;
  globalThis.document = { defaultView: { matchMedia: () => ({ matches }) } };
  try {
    return run();
  } finally {
    globalThis.document = previous;
  }
}

test("placementTransform 给出「已落在 to 的元素呈现为 from」所需的平移与缩放", () => {
  assert.deepEqual(
    placementTransform({ left: 10, top: 20, width: 100, height: 40 }, { left: 30, top: 10, width: 200, height: 20 }),
    { x: -20, y: 10, sx: 0.5, sy: 2 }
  );
  const same = { left: 40, top: 40, width: 60, height: 20 };
  assert.deepEqual(placementTransform(same, same), { x: 0, y: 0, sx: 1, sy: 1 });
});

test("缺少 matchMedia 时视为未开启减弱动态效果", () => {
  assert.equal(prefersReducedMotion({ defaultView: undefined }), false);
  assert.equal(prefersReducedMotion(undefined), false);
  assert.equal(prefersReducedMotion({ defaultView: { matchMedia: (query) => ({ matches: query.includes("reduce") }) } }), true);
});

// 列表容器：子元素由 items 给出，容器自身位于 (100, 500)，用于验证坐标与滚动无关。
function fakeList(items, origin = { left: 100, top: 500 }) {
  const container = {
    isConnected: true,
    appended: [],
    getBoundingClientRect: () => ({ left: origin.left, top: origin.top, width: 800, height: 600 }),
    querySelectorAll: () => items.map((item) => item.element),
    appendChild(node) { this.appended.push(node); },
  };
  for (const item of items) {
    item.element.dataset.flipId = item.id;
    item.element.getBoundingClientRect = () => ({ left: origin.left, top: origin.top + item.top, width: 700, height: 40 });
  }
  return container;
}

test("列表首次提交只记录位置，不播动画", () => {
  withReducedMotion(false, () => {
    const a = fakeElement({});
    const tracker = createFlipTracker();
    tracker.update(fakeList([{ id: "a", top: 0, element: a }]));
    assert.equal(a.calls.length, 0);
  });
});

test("列表重排时同一元素从旧坐标反向过渡到新坐标，移动期间提升层级", async () => {
  withReducedMotion(false, () => {
    const a = fakeElement({});
    const b = fakeElement({});
    const tracker = createFlipTracker();
    tracker.update(fakeList([{ id: "a", top: 0, element: a }, { id: "b", top: 40, element: b }]));
    tracker.update(fakeList([{ id: "b", top: 0, element: b }, { id: "a", top: 40, element: a }]));
    assert.equal(a.calls.length, 1);
    assert.equal(a.calls[0].keyframes[0].transform, "translate(0px, -40px) scale(1, 1)");
    assert.equal(a.calls[0].keyframes.at(-1).transform, "none");
    assert.equal(a.style.zIndex, "3");
    assert.equal(b.calls[0].keyframes[0].transform, "translate(0px, 40px) scale(1, 1)");
    assert.equal(a.calls[0].options.delay, MOTION.staggerMs);
    assert.equal(b.calls[0].options.delay, 0);
    assert.equal(a.calls[0].options.easing, MOTION.move);
  });
  await new Promise((resolve) => setTimeout(resolve, 0));
});

test("列表新出现的行在位移过半后淡入", () => {
  withReducedMotion(false, () => {
    const a = fakeElement({});
    const c = fakeElement({});
    const tracker = createFlipTracker();
    tracker.update(fakeList([{ id: "a", top: 0, element: a }]));
    tracker.update(fakeList([{ id: "a", top: 0, element: a }, { id: "c", top: 40, element: c }]));
    assert.equal(a.calls.length, 0);
    assert.deepEqual(c.calls[0].keyframes, [{ opacity: 0, transform: "translateY(4px)" }, { opacity: 1, transform: "none" }]);
    assert.equal(c.calls[0].options.delay, MOTION.flipMs * 0.5);
    assert.equal(c.calls[0].options.fill, "backwards");
  });
});

test("列表消失的行留一份不可交互的副本在原位淡出", async () => {
  let clone;
  withReducedMotion(false, () => {
    const a = fakeElement({});
    const b = fakeElement({});
    const tracker = createFlipTracker();
    const list = fakeList([{ id: "a", top: 0, element: a }, { id: "b", top: 40, element: b }]);
    tracker.update(list);
    const attributes = { "data-flip-id": "b" };
    clone = fakeElement({}, {
      isConnected: true,
      setAttribute(name, value) { attributes[name] = value; },
      removeAttribute(name) { delete attributes[name]; },
      remove() { this.isConnected = false; },
    });
    b.cloneNode = () => clone;
    const next = fakeList([{ id: "a", top: 0, element: a }]);
    tracker.update(next);
    assert.equal(next.appended.length, 1);
    assert.equal(next.appended[0], clone);
    assert.deepEqual(attributes, { "aria-hidden": "true", inert: "" });
    assert.equal(clone.style.left, "0px");
    assert.equal(clone.style.top, "40px");
    assert.equal(clone.style.pointerEvents, "none");
    assert.deepEqual(clone.calls[0].keyframes, [{ opacity: 1 }, { opacity: 0 }]);
    assert.equal(clone.calls[0].options.duration, MOTION.flipMs * 0.3);
    assert.equal(clone.isConnected, true);
  });
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.equal(clone.isConnected, false);
});

test("列表在减弱动态效果时移除位移，只保留淡入", () => {
  withReducedMotion(true, () => {
    const a = fakeElement({});
    const b = fakeElement({});
    const tracker = createFlipTracker();
    tracker.update(fakeList([{ id: "a", top: 0, element: a }, { id: "b", top: 40, element: b }]));
    tracker.update(fakeList([{ id: "b", top: 0, element: b }, { id: "a", top: 40, element: a }]));
    assert.equal(a.calls.length, 0);
    assert.equal(b.calls.length, 0);
    assert.equal(a.style.zIndex, undefined);
  });
});

test("列表在缺少 animate 的环境静默降级", () => {
  withReducedMotion(false, () => {
    const element = { dataset: {}, style: {}, getBoundingClientRect: () => ({ left: 0, top: 0, width: 10, height: 10 }) };
    const tracker = createFlipTracker();
    tracker.update(fakeList([{ id: "a", top: 0, element }]));
    tracker.update(fakeList([{ id: "a", top: 90, element }]));
    assert.doesNotThrow(() => tracker.reset());
  });
});

test("指示条首次直接落位到目标项且不播动画", () => {
  withReducedMotion(false, () => {
    const el = fakeIndicator();
    createIndicator().place(el, target(130, 60, 80, 30));
    assert.equal(el.style.left, "130px");
    assert.equal(el.style.top, "60px");
    assert.equal(el.style.width, "80px");
    assert.equal(el.style.height, "30px");
    assert.equal(el.calls.length, 0);
  });
});

test("指示条切换时先摆到目标项，再从上一项反向过渡，前缘先走", () => {
  withReducedMotion(false, () => {
    const indicator = createIndicator();
    const el = fakeIndicator();
    indicator.place(el, target(0, 0, 80, 30));
    indicator.move(el, target(200, 0, 80, 30));
    assert.equal(el.style.left, "200px");
    const [start, mid, end] = el.calls[0].keyframes;
    // 元素已摆在 200，先被拉回 0。
    assert.equal(start.transform, "translate(-200px, 0px) scale(1, 1)");
    // 向右移动时后缘是左缘：中途后缘走了 40%，前缘伸展（封顶 1.6 倍），高度压缩到 85%。
    assert.equal(mid.transform, "translate(-120px, 0px) scale(1.6, 0.85)");
    assert.equal(mid.offset, 0.55);
    assert.equal(start.transformOrigin, "left bottom");
    assert.equal(end.transform, "none");
    assert.deepEqual(
      { duration: el.calls[0].options.duration, easing: el.calls[0].options.easing },
      { duration: MOTION.indicatorMs, easing: MOTION.expand }
    );
  });
});

test("指示条纵向切换时伸展落在纵轴、宽度压缩", () => {
  withReducedMotion(false, () => {
    const indicator = createIndicator();
    const el = fakeIndicator();
    indicator.place(el, target(0, 0, 80, 30));
    indicator.move(el, target(0, 47, 80, 30));
    const [start, mid] = el.calls[0].keyframes;
    assert.equal(start.transform, "translate(0px, -47px) scale(1, 1)");
    assert.equal(start.transformOrigin, "right top");
    assert.equal(mid.transform, "translate(0px, -28.2px) scale(0.85, 1.6)");
  });
});

test("指示条中途再次切换时从当前视觉帧接管", () => {
  withReducedMotion(false, () => {
    const indicator = createIndicator();
    const el = fakeIndicator();
    indicator.place(el, target(0, 0, 80, 30));
    indicator.move(el, target(200, 0, 80, 30));
    // 动画进行到一半：视觉矩形位于 100。
    el.visual = { left: 100, top: 0, width: 80, height: 30 };
    indicator.move(el, target(400, 0, 80, 30));
    assert.equal(el.calls[0].cancelled, true);
    assert.equal(el.style.left, "400px");
    assert.equal(el.calls[1].keyframes[0].transform, "translate(-300px, 0px) scale(1, 1)");
  });
});

test("指示条在减弱动态效果时直接落位", () => {
  withReducedMotion(true, () => {
    const indicator = createIndicator();
    const el = fakeIndicator();
    indicator.place(el, target(0, 0, 80, 30));
    indicator.move(el, target(200, 0, 80, 30));
    assert.equal(el.style.left, "200px");
    assert.equal(el.calls.length, 0);
  });
});

test("指示条按 CSS 变量计算几何：延伸量、内缩、偏移与固定高度", () => {
  withReducedMotion(false, () => {
    const previous = globalThis.getComputedStyle;
    globalThis.getComputedStyle = (node) => ({ getPropertyValue: (name) => node.vars[name] || "" });
    try {
      const indicator = createIndicator();
      const el = fakeIndicator({ getBoundingClientRect: () => ({ left: 100, top: 50, width: 400, height: 600 }) });
      // 底部导航的横条：左右各内缩 9px、下移 5px、高 3px。
      Object.assign(el.vars, { "--indicator-inset-x": "9px", "--indicator-offset-y": "5px", "--indicator-height": "3px" });
      indicator.place(el, target(130, 60, 80, 30));
      assert.deepEqual(
        { left: el.style.left, top: el.style.top, width: el.style.width, height: el.style.height },
        { left: "39px", top: "15px", width: "62px", height: "3px" }
      );
      // 经典台账的索引签：无内缩与偏移，仅向右延伸 15px。
      el.vars = { "--indicator-extend": "15px" };
      indicator.place(el, target(130, 60, 80, 30));
      assert.deepEqual(
        { left: el.style.left, top: el.style.top, width: el.style.width, height: el.style.height },
        { left: "30px", top: "10px", width: "95px", height: "30px" }
      );
    } finally {
      globalThis.getComputedStyle = previous;
    }
  });
});

test("指示条 sync 在目标尺寸变化时校正落位，未变化时不动", () => {
  withReducedMotion(false, () => {
    const indicator = createIndicator();
    const el = fakeIndicator();
    indicator.place(el, target(0, 0, 80, 30));
    indicator.move(el, target(200, 0, 80, 30));
    indicator.sync(el, target(200, 0, 80, 30));
    assert.equal(el.calls.length, 1);
    assert.equal(el.calls[0].cancelled, false);
    indicator.sync(el, target(200, 0, 96, 30));
    assert.equal(el.style.width, "96px");
    assert.equal(el.calls[0].cancelled, true);
  });
});

test("跨节点延续：终点元素从起点矩形缩放到位，起点只用一次", () => {
  withReducedMotion(false, () => {
    const continuity = createContinuity();
    continuity.remember("title", fakeElement({ left: 40, top: 100, width: 120, height: 18 }));
    assert.equal(continuity.has("title"), true);
    const heading = fakeElement({ left: 700, top: 120, width: 300, height: 24 });
    continuity.continueFrom("title", heading, { duration: 200 });
    assert.equal(continuity.has("title"), false);
    assert.equal(heading.calls[0].keyframes[0].transform, "translate(-660px, -20px) scale(0.4, 0.75)");
    assert.equal(heading.calls[0].options.duration, 200);
    // 没有记录起点时只做淡入。
    const other = fakeElement({ left: 0, top: 0, width: 10, height: 10 });
    continuity.continueFrom("missing", other);
    assert.deepEqual(other.calls[0].keyframes, [{ opacity: 0 }, { opacity: 1 }]);
  });
});

test("跨节点延续在减弱动态效果时只保留淡入", () => {
  withReducedMotion(true, () => {
    const continuity = createContinuity();
    continuity.remember("title", fakeElement({ left: 40, top: 100, width: 120, height: 18 }));
    const heading = fakeElement({ left: 700, top: 120, width: 300, height: 24 });
    continuity.continueFrom("title", heading);
    assert.deepEqual(heading.calls[0].keyframes, [{ opacity: 0 }, { opacity: 1 }]);
    assert.equal(heading.calls[0].options.duration, MOTION.fadeMs);
  });
});

test("容器尺寸变化属于静态重排：重建基线不播动画，之后的真实重排照常过渡", () => {
  withReducedMotion(false, () => {
    const a = fakeElement({});
    const b = fakeElement({});
    const tracker = createFlipTracker();
    const wide = fakeList([{ id: "a", top: 0, element: a }, { id: "b", top: 40, element: b }]);
    wide.getBoundingClientRect = () => ({ left: 100, top: 500, width: 800, height: 600 });
    Object.defineProperty(wide, "clientWidth", { value: 800 });
    Object.defineProperty(wide, "clientHeight", { value: 600 });
    tracker.update(wide);
    // 窗口缩放：容器变窄，行位置随之下移。
    const narrow = fakeList([{ id: "a", top: 10, element: a }, { id: "b", top: 60, element: b }]);
    Object.defineProperty(narrow, "clientWidth", { value: 640 });
    Object.defineProperty(narrow, "clientHeight", { value: 600 });
    tracker.update(narrow);
    assert.equal(a.calls.length, 0);
    assert.equal(b.calls.length, 0);
    // 缩放之后的真实重排照常过渡。
    const reordered = fakeList([{ id: "b", top: 10, element: b }, { id: "a", top: 60, element: a }]);
    Object.defineProperty(reordered, "clientWidth", { value: 640 });
    Object.defineProperty(reordered, "clientHeight", { value: 600 });
    tracker.update(reordered);
    assert.equal(a.calls.length, 1);
    // a 已摆在 60，先被拉回旧位置 10。
    assert.equal(a.calls[0].keyframes[0].transform, "translate(0px, -50px) scale(1, 1)");
  });
});

test("触发源记录：点击后不久仍连接的控件才算数", () => {
  const listeners = {};
  const doc = {
    addEventListener(type, handler) { listeners[type] = handler; },
    ownerDocument: null,
  };
  trackTriggers(doc);
  trackTriggers(doc);
  assert.equal(Object.keys(listeners).length, 1);
  const button = { isConnected: true, ownerDocument: doc, closest: () => button };
  const inner = { closest: (selector) => (selector.includes("button") ? button : null) };
  listeners.click({ target: inner });
  assert.equal(lastTriggerElement({ doc }), button);
  button.isConnected = false;
  assert.equal(lastTriggerElement({ doc }), null);
  listeners.click({ target: { closest: () => null } });
  assert.equal(lastTriggerElement({ doc }), null);
});
