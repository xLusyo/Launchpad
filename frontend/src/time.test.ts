import { it, expect } from "vitest";
import { calendar, clock } from "./time";
const zone = "America/New_York";
it("skips the missing spring hour", () => {
  expect(clock(new Date("2026-03-08T06:59Z"), zone, "24h")).toBe("01:59");
  expect(clock(new Date("2026-03-08T07:00Z"), zone, "24h")).toBe("03:00");
});
it("repeats the fall hour", () => {
  for (const hour of ["05", "06"])
    expect(clock(new Date("2026-11-01T" + hour + ":30Z"), zone, "24h")).toBe(
      "01:30",
    );
});
it("uses the local calendar day", () => {
  const now = new Date("2026-12-18T01:00Z");
  expect(calendar(now, zone, "medium")).toBe("Dec 17, 2026");
  expect(calendar(now, "Asia/Manila", "medium")).toBe("Dec 18, 2026");
});
