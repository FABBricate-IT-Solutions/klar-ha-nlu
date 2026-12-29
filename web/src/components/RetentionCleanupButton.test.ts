import { describe, expect, it } from "vitest";
import { retentionQueryString } from "../api";
import { buildDeleteParams, countMatchingTimestamps } from "./RetentionCleanupButton";

describe("RetentionCleanupButton helpers", () => {
  const hour = 3_600_000;
  const now = new Date("2026-12-29T18:00:00Z").getTime();
  const timestamps = [
    now - 40 * 24 * hour, // 40d ago
    now - 10 * 24 * hour, // 10d ago
    now - 36 * hour, // 36h ago
    now - 3 * hour, // 3h ago
    now - 15 * 60_000, // 15m ago
  ];

  it("builds parameters and counts matches for age presets", () => {
    const p24 = buildDeleteParams("older_24h", now, "", "");
    expect(p24).toEqual({ older_than_hours: 24 });
    expect(countMatchingTimestamps(timestamps, p24, now)).toBe(3);

    const p7d = buildDeleteParams("older_7d", now, "", "");
    expect(p7d).toEqual({ older_than_hours: 168 });
    expect(countMatchingTimestamps(timestamps, p7d, now)).toBe(2);

    const p30d = buildDeleteParams("older_30d", now, "", "");
    expect(p30d).toEqual({ older_than_hours: 720 });
    expect(countMatchingTimestamps(timestamps, p30d, now)).toBe(1);
  });

  it("builds parameters and counts matches for last hour, all, and custom ranges", () => {
    const p1h = buildDeleteParams("last_1h", now, "", "");
    expect(countMatchingTimestamps(timestamps, p1h, now)).toBe(1);

    const pAll = buildDeleteParams("all", now, "", "");
    expect(pAll).toEqual({ all: true });
    expect(countMatchingTimestamps(timestamps, pAll, now)).toBe(5);

    const invalid = buildDeleteParams("custom", now, "2026-12-29T18:00", "2026-12-29T12:00");
    expect(invalid).toBeNull();
    expect(countMatchingTimestamps(timestamps, invalid, now)).toBe(0);

    const empty = buildDeleteParams("custom", now, "", "");
    expect(empty).toBeNull();
  });

  it("formats retention query strings cleanly", () => {
    expect(retentionQueryString({ all: true })).toBe("?all=true");
    expect(retentionQueryString({ older_than_hours: 24 })).toBe("?older_than_hours=24");
    expect(retentionQueryString({ from_ms: 1000, to_ms: 2000 })).toBe("?from_ms=1000&to_ms=2000");
  });
});
