// Spatial navigation for controller and keyboard, plus a stack of button handlers.
import { on } from "./api";
import { app } from "./state.svelte";

export const motion = () => matchMedia("(prefers-reduced-motion: reduce)").matches ? "instant" : "smooth";

// Finish a step before the next controller repeat. A new input cancels the prior step.
const frames = new WeakMap<HTMLElement,number>();
export function scrollToTarget(el:HTMLElement, axis:"scrollLeft"|"scrollTop", target:number) {
  const stop = () => {
    const frame = frames.get(el);
    if (frame != null) cancelAnimationFrame(frame);
    frames.delete(el);
  };
  stop();
  const from = el[axis];
  if (motion() === "instant" || Math.abs(from - target) < 1) { el[axis] = target; return; }
  const start = performance.now();
  function step(now:number) {
    const t = Math.min(1, Math.max(0, (now - start) / 135));
    el[axis] = target + (from - target) * (1 - t) ** 3;
    if (t < 1 && el.isConnected) frames.set(el,requestAnimationFrame(step));
    else frames.delete(el);
  }
  frames.set(el,requestAnimationFrame(step));
  return stop;
}

const FOCUSABLE =
  'button:not([disabled]):not([tabindex="-1"]), a[href], input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex="0"]';

export type Dir = "up" | "down" | "left" | "right";
type Handler = (button: string, repeat: boolean) => boolean | void;
const handlers: Handler[] = [];

/** Register a handler; it gets buttons first while it's the newest. Returns an unregister fn. */
export function pushHandler(h: Handler): () => void {
  handlers.push(h);
  return () => {
    const i = handlers.lastIndexOf(h);
    if (i >= 0) handlers.splice(i, 1);
  };
}

export function navScope(): HTMLElement {
  const scopes = document.querySelectorAll<HTMLElement>("[data-nav-scope]");
  return scopes[scopes.length - 1] ?? document.body;
}

function visible(el: HTMLElement) {
  const r = el.getBoundingClientRect();
  if (r.width === 0 || r.height === 0) return false;
  const st = getComputedStyle(el);
  return st.visibility !== "hidden" && st.display !== "none";
}

export function focusables(root: HTMLElement = navScope()): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((e) => !root.contains(e.closest("[data-nav-skip]")) && visible(e));
}

export function focusFirst(root: HTMLElement = navScope()) {
  const pref = root.querySelector<HTMLElement>("[data-nav-default]");
  const el = pref && visible(pref) ? pref : focusables(root)[0];
  el?.focus({ preventScroll: false });
  el?.scrollIntoView({ block: "nearest", inline: "nearest" });
}

export function move(dir: Dir): boolean {
  const scope = navScope();
  const cur = document.activeElement as HTMLElement | null;
  if (!cur || cur === document.body || !scope.contains(cur) || scope.contains(cur.closest("[data-nav-skip]"))) { focusFirst(scope); return true; }
  // Grid navigation uses the layout column, independent of card transforms or in-flight scrolling.
  const card = cur.closest<HTMLElement>("[data-game]");
  if (card && card.parentElement) {
    const grid = card.parentElement;
    const cols = getComputedStyle(grid).gridTemplateColumns.split(" ").length;
    const index = Array.prototype.indexOf.call(grid.children, card);
    const step = dir === "up" ? -cols : dir === "down" ? cols : dir === "left" ? -1 : 1;
    const next = index + step;
    const sameRow = Math.floor(index / cols) === Math.floor(next / cols);
    if (dir === "up" || dir === "down" || sameRow) {
      const target = grid.children[next]?.querySelector<HTMLElement>("button.art");
      if (target) {
        target.focus({ preventScroll: true });
        const parent = app.scroller;
        if (parent) {
          const box = parent.getBoundingClientRect();
          const item = grid.children[next].getBoundingClientRect();
          const top = box.top + 52, bottom = box.bottom - 16;
          const shift = item.top < top ? item.top - top : Math.max(0,item.bottom - bottom);
          scrollToTarget(parent,"scrollTop",parent.scrollTop + shift);
        }
        return true;
      }
    }
    if (dir === "right" || dir === "down") return false;
  }
  const a = cur.getBoundingClientRect();
  const ac = { x: a.left + a.width / 2, y: a.top + a.height / 2 };
  let best: HTMLElement | null = null;
  let bestScore = Infinity;
  for (const el of focusables(scope)) {
    if (el === cur) continue;
    const b = el.getBoundingClientRect();
    const bc = { x: b.left + b.width / 2, y: b.top + b.height / 2 };
    let main = 0, cross = 0;
    if (dir === "right") { if (b.left < a.right - 4) continue; main = b.left - a.right; cross = Math.abs(bc.y - ac.y); }
    if (dir === "left") { if (b.right > a.left + 4) continue; main = a.left - b.right; cross = Math.abs(bc.y - ac.y); }
    if (dir === "down") { if (b.top < a.bottom - 4) continue; main = b.top - a.bottom; cross = Math.abs(bc.x - ac.x); }
    if (dir === "up") { if (b.bottom > a.top + 4) continue; main = a.top - b.bottom; cross = Math.abs(bc.x - ac.x); }
    // Overlap on the cross axis is strongly preferred (stay in row/column).
    const overlap = dir === "left" || dir === "right"
      ? Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top)
      : Math.min(a.right, b.right) - Math.max(a.left, b.left);
    const score = Math.max(main, 0) + cross * (overlap > 0 ? 0.3 : 2.5);
    if (score < bestScore) { bestScore = score; best = el; }
  }
  if (best) {
    best.focus({ preventScroll: true });
    best.scrollIntoView({ block: "nearest", inline: "nearest", behavior: motion() });
    return true;
  }
  return false;
}

function dispatch(button: string, repeat: boolean) {
  document.body.classList.add("pad");
  const scope = navScope();
  const first = scope === document.body ? 0 : handlers.length - 1;
  for (let i = handlers.length - 1; i >= Math.max(0, first); i--) {
    if (handlers[i](button, repeat)) return;
  }
  if (button === "up" || button === "down" || button === "left" || button === "right") { move(button); return; }
  if (button === "a" && !repeat) {
    const el = document.activeElement as HTMLElement | null;
    if (el && el !== document.body && scope.contains(el)) {
      if (el instanceof HTMLInputElement && el.type === "checkbox") el.click();
      else if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) el.focus();
      else el.click();
    } else focusFirst();
  }
}

export function initNav() {
  function navigate(forward: boolean) {
    if (app.bigPicture || app.dialog || navScope() !== document.body) {
      if (!forward) dispatch("b", false);
    } else if (forward) app.forward();
    else app.back();
  }
  for (const kind of ["mousedown", "mouseup", "auxclick"] as const) {
    window.addEventListener(kind, (e) => {
      if (e.button !== 3 && e.button !== 4) return;
      e.preventDefault();
      e.stopPropagation();
      if (kind === "mouseup") navigate(e.button === 4);
    }, true);
  }
  on<{ button: string; repeat: boolean }>("gamepad", (e) => dispatch(e.button, e.repeat));
  window.addEventListener("mousemove", () => document.body.classList.remove("pad"), { passive: true });
  window.addEventListener("keydown", (e) => {
    if (e.altKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
      e.preventDefault();
      if (!e.repeat) navigate(e.key === "ArrowRight");
      return;
    }
    const t = e.target as HTMLElement;
    const typing = t instanceof HTMLInputElement && !["checkbox", "range", "radio"].includes(t.type) || t instanceof HTMLTextAreaElement || t instanceof HTMLSelectElement;
    const map: Record<string, string> = { ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right" };
    if (e.key === "Escape") { e.preventDefault(); if (e.repeat) return; dispatch("b", false); document.body.classList.remove("pad"); return; }
    if (e.repeat && ["F11", "Escape"].includes(e.key)) return;
    if (e.key === "F11") { e.preventDefault(); dispatch("start", false); return; }
    if (typing) return;
    if (map[e.key]) {
      // Let native controls keep arrows when it makes sense.
      e.preventDefault();
      dispatch(map[e.key], e.repeat);
      document.body.classList.add("pad");
    } else if (e.key === "Enter" && (t === document.body || !t)) {
      dispatch("a", false);
    } else if (e.key === "/" || (e.key === "f" && (e.ctrlKey || e.metaKey))) {
      e.preventDefault();
      dispatch("select", false);
    }
  });
}
