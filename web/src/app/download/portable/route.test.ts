import { describe, expect, it } from "vitest";
import { GET } from "./route";

describe("GET /download/portable", () => {
  it("redirects to the stable portable zip asset", async () => {
    const response = GET();

    expect(response.status).toBe(302);
    expect(response.headers.get("location")).toBe(
      "https://github.com/mrakiyaaa/shothop/releases/latest/download/ShotHop_x64-portable.zip",
    );
  });
});
