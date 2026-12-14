// Spatial navigation for controller and keyboard, plus a stack of button handlers.
import { on } from "./api";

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
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((e) => !e.closest("[data-nav-skip]") && visible(e));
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
  if (!cur || cur === document.body || !scope.contains(cur)) { focusFirst(scope); return true; }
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
    best.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "smooth" });
    return true;
  }
  return false;
}

function dispatch(button: string, repeat: boolean) {
  document.body.classList.add("pad");
  for (let i = handlers.length - 1; i >= 0; i--) {
    if (handlers[i](button, repeat)) return;
  }
  if (button === "up" || button === "down" || button === "left" || button === "right") { move(button); return; }
  if (button === "a" && !repeat) {
    const el = document.activeElement as HTMLElement | null;
    if (el && el !== document.body) {
      if (el instanceof HTMLInputElement && el.type === "checkbox") el.click();
      else if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) el.focus();
      else el.click();
    } else focusFirst();
  }
}

export function initNav() {
  on<{ button: string; repeat: boolean }>("gamepad", (e) => dispatch(e.button, e.repeat));
  window.addEventListener("mousemove", () => document.body.classList.remove("pad"), { passive: true });
  window.addEventListener("keydown", (e) => {
    const t = e.target as HTMLElement;
    const typing = t instanceof HTMLInputElement && !["checkbox", "range", "radio"].includes(t.type) || t instanceof HTMLTextAreaElement || t instanceof HTMLSelectElement;
    const map: Record<string, string> = { ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right" };
    if (e.key === "Escape") { e.preventDefault(); dispatch("b", false); document.body.classList.remove("pad"); return; }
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
