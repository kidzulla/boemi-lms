import { createFocusGuard } from "./focus-guard";

function fakeDocument() {
  let state: DocumentVisibilityState = "visible";
  const target = new EventTarget();
  return {
    target,
    setVisibility(next: DocumentVisibilityState) {
      state = next;
      target.dispatchEvent(new Event("visibilitychange"));
    },
    get doc() {
      return {
        get visibilityState() {
          return state;
        },
        addEventListener: target.addEventListener.bind(target),
        removeEventListener: target.removeEventListener.bind(target),
      } as unknown as Document;
    },
  };
}

function fakeWindow() {
  const target = new EventTarget();
  return {
    win: {
      addEventListener: target.addEventListener.bind(target),
      removeEventListener: target.removeEventListener.bind(target),
    } as unknown as Window,
    fire: (type: string) => target.dispatchEvent(new Event(type)),
    dispatch: (event: Event) => target.dispatchEvent(event),
  };
}

describe("createFocusGuard", () => {
  it("reports tab_hidden only when hidden longer than the threshold", () => {
    let clock = 1000;
    const d = fakeDocument();
    const w = fakeWindow();
    const onViolation = vi.fn();
    createFocusGuard({
      thresholdMs: 2000,
      onViolation,
      now: () => clock,
      doc: d.doc,
      win: w.win,
    });

    d.setVisibility("hidden");
    clock += 1500;
    d.setVisibility("visible");
    expect(onViolation).not.toHaveBeenCalled();

    d.setVisibility("hidden");
    clock += 3200;
    d.setVisibility("visible");
    expect(onViolation).toHaveBeenCalledWith("tab_hidden", 3200);
  });

  it("reports window_blur for a long blur while the page stays visible, once", () => {
    let clock = 0;
    const d = fakeDocument();
    const w = fakeWindow();
    const onViolation = vi.fn();
    createFocusGuard({
      thresholdMs: 2000,
      onViolation,
      now: () => clock,
      doc: d.doc,
      win: w.win,
    });

    w.fire("blur");
    clock += 2500;
    w.fire("focus");
    expect(onViolation).toHaveBeenCalledTimes(1);
    expect(onViolation).toHaveBeenCalledWith("window_blur", 2500);

    // Blur then hidden (switching app on desktop): counted as tab_hidden only.
    w.fire("blur");
    clock += 100;
    d.setVisibility("hidden");
    clock += 5000;
    d.setVisibility("visible");
    w.fire("focus");
    expect(onViolation).toHaveBeenCalledTimes(2);
    expect(onViolation).toHaveBeenLastCalledWith("tab_hidden", 5000);
  });

  it("calls onPageHide and stops after dispose", () => {
    const d = fakeDocument();
    const w = fakeWindow();
    const onViolation = vi.fn();
    const onPageHide = vi.fn();
    const guard = createFocusGuard({
      thresholdMs: 0,
      onViolation,
      onPageHide,
      now: () => 0,
      doc: d.doc,
      win: w.win,
    });
    w.fire("pagehide");
    expect(onPageHide).toHaveBeenCalledTimes(1);
    guard.dispose();
    w.fire("pagehide");
    d.setVisibility("hidden");
    d.setVisibility("visible");
    expect(onPageHide).toHaveBeenCalledTimes(1);
    expect(onViolation).not.toHaveBeenCalled();
  });

  it("asks the browser to confirm leaving while active, not after dispose", () => {
    const w = fakeWindow();
    const guard = createFocusGuard({
      thresholdMs: 0,
      onViolation: vi.fn(),
      now: () => 0,
      doc: fakeDocument().doc,
      win: w.win,
    });
    const leave = () => {
      const event = new Event("beforeunload", { cancelable: true });
      w.dispatch(event);
      return event.defaultPrevented;
    };
    expect(leave()).toBe(true);
    guard.dispose();
    expect(leave()).toBe(false);
  });
});
