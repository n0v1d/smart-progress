import { describe, expect, it } from "vitest";
import { formatDone } from "./format";

describe("a day's progress in words", () => {
  it("names minutes on both sides", () => {
    expect(formatDone("30", "60", { method: "time", unit_label: "minutes" })).toBe("30 m of 1 h");
  });

  it("names a counted unit once", () => {
    expect(formatDone("1", "3", { method: "count", unit_label: "videos" })).toBe("1 of 3 videos");
    expect(formatDone("3", "2", { method: "tasks", unit_label: "tasks" })).toBe("3 tasks, goal 2");
    expect(formatDone("90", "60", { method: "time", unit_label: "minutes" })).toBe(
      "1 h 30 m, goal 1 h",
    );
  });
});
