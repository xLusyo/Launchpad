import { afterEach, expect, test, vi } from "vitest";
import { useTaskDetailView } from "./useTaskDetailView";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test("defaults to the sidebar for missing or unknown preferences", () => {
  const getItem = vi.fn().mockReturnValueOnce(null).mockReturnValue("board");
  vi.stubGlobal("localStorage", { getItem });

  expect(useTaskDetailView().view.value).toBe("sidebar");
  expect(useTaskDetailView().view.value).toBe("sidebar");
});

test("remembers the chosen layout when another task opens", () => {
  const storage = new Map<string, string>();
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => storage.get(key) ?? null,
    setItem: (key: string, value: string) => storage.set(key, value),
  });

  for (const layout of ["modal", "fullscreen", "sidebar"] as const) {
    const { view, selectView } = useTaskDetailView();
    selectView(layout);
    expect(view.value).toBe(layout);
    expect(useTaskDetailView().view.value).toBe(layout);
  }
});

test("still switches layouts when local storage is unavailable", () => {
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
  vi.stubGlobal("localStorage", undefined);

  const { view, selectView } = useTaskDetailView();
  expect(view.value).toBe("sidebar");
  selectView("fullscreen");
  expect(view.value).toBe("fullscreen");
  expect(warn).toHaveBeenCalledTimes(2);
});
