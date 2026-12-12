import { describe, expect, it } from "vitest";
import { HISTORY_LIMIT, addToHistory } from "./useHistory";
import { copied } from "@/test/fixtures";

describe("addToHistory", () => {
  it("puts the newest first without duplicates", () => {
    const a = copied({ id: 1 });
    const b = copied({ id: 2 });
    expect(addToHistory([a], b).map((i) => i.id)).toEqual([2, 1]);
    expect(addToHistory([b, a], a).map((i) => i.id)).toEqual([1, 2]);
  });

  it("keeps at most 20", () => {
    let items = [copied({ id: 0 })];
    for (let i = 1; i <= 25; i++) items = addToHistory(items, copied({ id: i }));
    expect(items).toHaveLength(HISTORY_LIMIT);
    expect(items[0].id).toBe(25);
    expect(items[HISTORY_LIMIT - 1].id).toBe(6);
  });
});
