import { describe, it, expect, vi, beforeEach } from "vitest";
import { useSetting, TOAST_EVENT, triggerToast } from "./useSetting";

describe("useSetting hook logic", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
  });

  it("triggerToast mendispatch custom event pada window bila tersedia", () => {
    const listener = vi.fn();
    const fakeWindow = {
      dispatchEvent: listener,
    };
    vi.stubGlobal("window", fakeWindow);

    triggerToast("Pengaturan gagal disimpan");
    expect(listener).toHaveBeenCalledWith(
      expect.objectContaining({
        type: TOAST_EVENT,
        detail: "Pengaturan gagal disimpan",
      }),
    );

    vi.unstubAllGlobals();
  });

  it("useSetting mengekspor fungsi yang valid", () => {
    expect(typeof useSetting).toBe("function");
    expect(TOAST_EVENT).toBe("kaset:toast");
  });
});
