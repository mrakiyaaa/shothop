import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

describe("App", () => {
  beforeEach(() => {
    invoke.mockReset();
  });

  it("asks the core for the adb version and renders it", async () => {
    invoke.mockResolvedValue({ adb: "1.0.41", platformTools: "37.0.3-16887417" });

    render(<App />);

    expect(screen.getByRole("status")).toHaveTextContent("Checking the bundled adb...");
    expect(await screen.findByTestId("adb-version")).toHaveTextContent(
      "1.0.41 (Platform-Tools 37.0.3-16887417)",
    );
    expect(invoke).toHaveBeenCalledWith("adb_version");
  });

  it("renders the version without a Platform-Tools release", async () => {
    invoke.mockResolvedValue({ adb: "1.0.39", platformTools: null });

    render(<App />);

    expect(await screen.findByTestId("adb-version")).toHaveTextContent(/^1\.0\.39$/);
  });

  it("shows the error when adb can't run", async () => {
    invoke.mockRejectedValue("could not start the bundled adb: not found");

    render(<App />);

    expect(
      await screen.findByText("Could not run adb: could not start the bundled adb: not found"),
    ).toBeInTheDocument();
  });
});
