import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { iphoneSetupUrl } from "@/config/iphone";
import { HelpScreen } from "./HelpScreen";
import { Troubleshooting } from "./Troubleshooting";
import { topicFor } from "@/lib/troubleshooting";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

function section(topic: string): HTMLDetailsElement {
  const el = screen.getByTestId("troubleshooting").querySelector(`[data-topic="${topic}"]`);
  if (!(el instanceof HTMLDetailsElement)) throw new Error(`no section ${topic}`);
  return el;
}

describe("Troubleshooting", () => {
  it("the iPhone topic links to the setup guide on the website", () => {
    invoke.mockResolvedValue(null);
    render(<Troubleshooting topic="iphone" />);
    const iphone = section("iphone");
    expect(iphone).toHaveTextContent(iphoneSetupUrl.replace("https://", ""));
    fireEvent.click(screen.getByRole("button", { name: "Open the setup guide" }));
    expect(invoke).toHaveBeenCalledWith("open_iphone_guide");
  });

  it("covers the four problems the runbook names", () => {
    render(<Troubleshooting />);
    expect(screen.getByText("ShotHop doesn't find my phone")).toBeInTheDocument();
    expect(screen.getByText('Stuck on "Waiting for you to tap Allow"')).toBeInTheDocument();
    expect(screen.getByText(/Wi-Fi won't connect/)).toBeInTheDocument();
    expect(screen.getByText("HarmonyOS NEXT isn't supported")).toBeInTheDocument();
    // All closed by default.
    for (const topic of ["not_found", "unauthorized", "wifi_blocked", "harmonyos_next"]) {
      expect(section(topic).open).toBe(false);
    }
  });

  it("opens the given topic", () => {
    render(<Troubleshooting topic="wifi_blocked" />);
    const wifi = section("wifi_blocked");
    expect(wifi.open).toBe(true);
    expect(wifi).toHaveTextContent("hotspot");
    expect(section("not_found").open).toBe(false);
  });

  it("explains each fix", () => {
    render(<Troubleshooting />);
    expect(section("unauthorized")).toHaveTextContent("Revoke USB debugging authorizations");
    expect(section("not_found")).toHaveTextContent("data cable");
    expect(section("harmonyos_next")).toHaveTextContent("HarmonyOS 2, 3 and 4");
    expect(section("not_copied")).toHaveTextContent("Extra screenshot folders");
  });

  it("picks a topic for wizard connect problems", () => {
    expect(topicFor("needs_authorization")).toBe("unauthorized");
    expect(topicFor("waiting")).toBe("not_found");
    expect(topicFor("error")).toBe("not_found");
    expect(topicFor("reconnecting")).toBe("wifi_blocked");
    expect(topicFor("connected")).toBeUndefined();
  });
});

describe("HelpScreen", () => {
  it("goes back, runs setup again and points to Export logs", () => {
    const onBack = vi.fn();
    const onRunSetup = vi.fn();
    render(<HelpScreen topic="unauthorized" onBack={onBack} onRunSetup={onRunSetup} />);
    expect(screen.getByRole("heading", { name: "Help" })).toBeInTheDocument();
    expect(section("unauthorized").open).toBe(true);
    expect(screen.getByTestId("help-screen")).toHaveTextContent("Export logs");
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    fireEvent.click(screen.getByRole("button", { name: "Run setup again" }));
    expect(onBack).toHaveBeenCalledOnce();
    expect(onRunSetup).toHaveBeenCalledOnce();
  });
});
