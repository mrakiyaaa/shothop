import { describe, expect, it } from "vitest";
import { GET } from "./route";

describe("GET /download", () => {
  it("redirects to the stable installer asset", async () => {
    const response = GET();

    expect(response.status).toBe(302);
    expect(response.headers.get("location")).toBe(
      "https://github.com/mrakiyaaa/shothop/releases/latest/download/ShotHop_x64-setup.exe",
    );
  });
});
