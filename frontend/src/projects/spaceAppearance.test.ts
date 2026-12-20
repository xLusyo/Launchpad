import { describe, expect, it } from "vitest";
import { resolveAppearance } from "./spaceAppearance";

describe("space appearance", () => {
  it("keeps the original automatic rotation as new presets are added", () => {
    expect(
      Array.from({ length: 7 }, (_, index) => resolveAppearance(index + 1)),
    ).toEqual([
      { icon: "box", color: "green" },
      { icon: "layers", color: "blue" },
      { icon: "orbit", color: "purple" },
      { icon: "hexagon", color: "orange" },
      { icon: "component", color: "indigo" },
      { icon: "shapes", color: "pink" },
      { icon: "box", color: "green" },
    ]);
  });

  it("resolves each override independently and resets to the space defaults", () => {
    expect(resolveAppearance(8, { icon: "rocket", color: null })).toEqual({
      icon: "rocket",
      color: "blue",
    });
    expect(resolveAppearance(8, { icon: null, color: "cyan" })).toEqual({
      icon: "layers",
      color: "cyan",
    });
    expect(resolveAppearance(8, { icon: null, color: null })).toEqual(
      resolveAppearance(8),
    );
    expect(resolveAppearance(8, { icon: "palette", color: "slate" })).toEqual({
      icon: "palette",
      color: "slate",
    });
  });
});
