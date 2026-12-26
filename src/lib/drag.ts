// Dragging buttons onto other buttons, with the mouse or a finger. Pointer events rather than
// HTML drag and drop, which the app window uses for files.

type Options = {
  /** What follows the pointer. */
  label: string;
  color: string;
  /** Elements that can take the drop. */
  targets: string;
  /** The target under the pointer, at every move. */
  over: (target: HTMLElement | null, y: number) => void;
  /** False: it was put back where it came from, so it was no more than a press. */
  drop: (target: HTMLElement, y: number) => boolean | void;
  /** A button that does something when pressed (a scene during a service): let go over it again it is still a press, so
   *  that a shaky hand never loses one. */
  press?: HTMLElement;
  /** How far it is pulled before it is a drag, in pixels. */
  pull?: number;
};

/** Call from `onpointerdown`. It only becomes a drag after the pointer moves a little, so a press still clicks. */
export function drag(e: PointerEvent, options: Options) {
  if (e.button !== 0) return;
  const start = { x: e.clientX, y: e.clientY };
  let ghost: HTMLElement | undefined;
  let target: HTMLElement | null = null;

  const move = (m: PointerEvent) => {
    if (m.pointerId !== e.pointerId) return;
    if (!ghost) {
      if (Math.hypot(m.clientX - start.x, m.clientY - start.y) < (options.pull ?? 6)) return;
      ghost = document.createElement("div");
      ghost.className = "drag-ghost";
      ghost.textContent = options.label;
      ghost.style.setProperty("--color", options.color);
      document.body.append(ghost);
      document.body.classList.add("dragging");
    }
    ghost.style.translate = `${m.clientX + 12}px ${m.clientY + 12}px`;
    const found = document.elementFromPoint(m.clientX, m.clientY)?.closest<HTMLElement>(options.targets) ?? null;
    options.over((target = found), m.clientY);
  };

  const end = (u: PointerEvent) => {
    if (u.pointerId !== e.pointerId) return;
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", end);
    window.removeEventListener("pointercancel", end);
    if (!ghost) return;
    ghost.remove();
    document.body.classList.remove("dragging");
    options.over(null, u.clientY);
    if (!target && options.press?.contains(document.elementFromPoint(u.clientX, u.clientY))) return;
    // The press ends in a click, which must not fire the button it was dropped on.
    // When the press ended over another button, there may be no click at all, so stop waiting
    // for one at the next press.
    const swallow = (c: Event) => c.stopPropagation();
    const stop = () => window.removeEventListener("click", swallow, { capture: true });
    window.addEventListener("click", swallow, { capture: true, once: true });
    window.addEventListener("pointerdown", stop, { capture: true, once: true });
    if (u.type === "pointerup" && target && options.drop(target, u.clientY) === false) stop();
  };

  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", end);
  window.addEventListener("pointercancel", end);
}
