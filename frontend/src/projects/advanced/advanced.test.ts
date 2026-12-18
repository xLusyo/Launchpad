import { describe, expect, it } from "vitest";
import type { Task } from "../tasks/tasks";
import { calendarDays, calendarEvents, monthOffset } from "./calendar";
import { renderDescription } from "./markdown";
import { formatDuration } from "./advanced";

describe("project Calendar", () => {
  it("honors the configured week start and handles month boundaries", () => {
    expect(calendarDays("2028-02", 1)[0].iso).toBe("2028-01-31");
    expect(calendarDays("2028-02", 0)[0].iso).toBe("2028-01-30");
    expect(
      calendarDays("2028-02", 1).filter(({ inMonth }) => inMonth),
    ).toHaveLength(29);
    expect(monthOffset("2026-12", 1)).toBe("2027-01");
  });

  it("keeps date-only events together on their date and respects the List filter", () => {
    const task: Task = {
      id: 1,
      title: "Ship",
      listId: 2,
      parentTaskId: null,
      statusId: 1,
      description: "",
      priority: "none",
      createdAt: "2028-02-01T00:00:00Z",
      updatedAt: "2028-02-01T00:00:00Z",
      startDate: "2028-02-29",
      dueDate: "2028-02-29",
      completedAt: null,
      archivedAt: null,
      estimateMinutes: null,
      recurrence: null,
    };
    expect(calendarEvents([task], null).get("2028-02-29")).toEqual([
      { task, kind: "Starts and due" },
    ]);
    expect(calendarEvents([task], 1).size).toBe(0);
    const split = { ...task, startDate: "2028-02-27" };
    expect(
      [...calendarEvents([split], 2).values()].map(([event]) => event.kind),
    ).toEqual(["Starts", "Due"]);
  });
});

describe("task descriptions and durations", () => {
  it("renders Markdown without executable HTML, unsafe links, or remote image requests", () => {
    const output = renderDescription(
      "## Plan\n\n**Important**\n\n<script>alert(1)</script>\n\n[unsafe](javascript:alert)\n\n![photo](https://example.com/photo.png)\n\n[site](https://example.com)",
    );
    expect(output).toContain("<h2>Plan</h2>");
    expect(output).toContain("<strong>Important</strong>");
    expect(output).not.toContain("<script>");
    expect(output).not.toContain('href="javascript:');
    expect(output).not.toContain("<img");
    expect(output).toContain('rel="noopener noreferrer"');
  });

  it("shows elapsed time in whole minutes without negative counters", () => {
    expect(formatDuration(-60)).toBe("0m");
    expect(formatDuration(7199)).toBe("1h 59m");
  });
});
