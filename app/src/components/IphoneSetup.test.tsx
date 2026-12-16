import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { IphoneSetup } from "./IphoneSetup";
import type { IphoneStatus } from "@/lib/api";
import { iphoneSetupUrl, iphoneShortcutUrl } from "@/config/iphone";
import { TEST_TOKEN, iphonePairing, iphoneStatus, listening } from "@/test/fixtures";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const LINK = "https://www.icloud.com/shortcuts/0123456789abcdef";

/** Answers the iPhone commands; counts pairing fetches. */
function answer(overrides: Record<string, unknown> = {}) {
  const replies: Record<string, unknown> = {
    get_iphone_pairing: iphonePairing(),
    qr_code_svg: '<svg data-qr="shortcut"></svg>',
    open_iphone_guide: null,
    ...overrides,
  };
  invoke.mockImplementation((command: string) => {
    if (!(command in replies)) return Promise.reject(`unexpected command ${command}`);
    const reply = replies[command];
    return reply instanceof Error ? Promise.reject(reply.message) : Promise.resolve(reply);
  });
}

function setup(status: IphoneStatus | null, enabled = true, shortcutUrl = "") {
  const onEnable = vi.fn();
  const onHelp = vi.fn();
  const view = (s: IphoneStatus | null) => (
    <IphoneSetup
      status={s}
      enabled={enabled}
      busy={false}
      onEnable={onEnable}
      onHelp={onHelp}
      shortcutUrl={shortcutUrl}
    />
  );
  const result = render(view(status));
  return { onEnable, onHelp, rerender: (s: IphoneStatus | null) => result.rerender(view(s)) };
}

function pairingFetches() {
  return invoke.mock.calls.filter(([c]) => c === "get_iphone_pairing").length;
}

afterEach(() => {
  invoke.mockReset();
});

describe("IphoneSetup", () => {
  it("ships without a shortcut link: building it from the setup guide is the normal way", () => {
    expect(iphoneShortcutUrl).toBe("");
  });

  it("off: explains and offers to turn it on, with no QR codes", () => {
    answer();
    const { onEnable } = setup(iphoneStatus(), false);
    expect(screen.getByTestId("iphone-setup")).toHaveAttribute("data-state", "off");
    expect(screen.getByTestId("iphone-state")).toHaveTextContent("Receiving from iPhone is off.");
    fireEvent.click(screen.getByRole("button", { name: "Turn on Receive from iPhone" }));
    expect(onEnable).toHaveBeenCalledOnce();
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
    expect(invoke).not.toHaveBeenCalled();
  });

  it("points at the website's iPhone setup guide", () => {
    expect(iphoneSetupUrl).toBe("https://shothop.lakshitha.me/iphone-setup");
  });

  it("without iphoneShortcutUrl: shows a QR of the setup guide and opens it", async () => {
    answer({ qr_code_svg: '<svg data-qr="guide"></svg>' });
    setup(listening());
    const guide = screen.getByTestId("shortcut-guide");
    expect(guide).toHaveTextContent("You build the shortcut once on your iPhone");
    expect(guide).toHaveTextContent("Scan with your iPhone camera to open the setup guide");
    expect(screen.getByRole("heading", { name: "1. Build the shortcut" })).toBeInTheDocument();
    expect(screen.queryByText(/not set yet|coming soon/i)).not.toBeInTheDocument();
    const qr = await screen.findByTestId("guide-qr");
    expect(invoke).toHaveBeenCalledWith("qr_code_svg", { text: iphoneSetupUrl });
    expect(invoke).not.toHaveBeenCalledWith("qr_code_svg", { text: "" });
    expect(qr).toHaveAccessibleName("QR code to open the iPhone setup guide");
    expect(qr.getAttribute("src")).toContain(encodeURIComponent('data-qr="guide"'));
    expect(screen.queryByTestId("shortcut-qr")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Open the shortcut recipe" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Open the setup guide" }));
    expect(invoke).toHaveBeenCalledWith("open_iphone_guide");
    await screen.findByTestId("pairing-qr");
  });

  it("shows why the guide didn't open", async () => {
    answer({ open_iphone_guide: new Error("Couldn't open the browser.") });
    setup(listening());
    fireEvent.click(screen.getByRole("button", { name: "Open the setup guide" }));
    expect(await screen.findByText("Couldn't open the browser.")).toBeInTheDocument();
  });

  it("with iphoneShortcutUrl: shows QR 1 for the link", async () => {
    answer();
    setup(listening(), true, LINK);
    const qr = await screen.findByTestId("shortcut-qr");
    expect(invoke).toHaveBeenCalledWith("qr_code_svg", { text: LINK });
    expect(screen.getByRole("heading", { name: "1. Install the shortcut" })).toBeInTheDocument();
    expect(qr.getAttribute("src")).toMatch(/^data:image\/svg\+xml/);
    expect(qr.getAttribute("src")).toContain(encodeURIComponent('data-qr="shortcut"'));
    expect(screen.getByText(LINK)).toBeInTheDocument();
    expect(screen.queryByTestId("shortcut-guide")).not.toBeInTheDocument();
    expect(screen.queryByTestId("guide-qr")).not.toBeInTheDocument();
    expect(invoke).not.toHaveBeenCalledWith("qr_code_svg", { text: iphoneSetupUrl });
    fireEvent.click(screen.getByRole("button", { name: "Setup guide" }));
    expect(invoke).toHaveBeenCalledWith("open_iphone_guide");
  });

  it("QR 2 holds the pairing payload, and the token is never shown as text", async () => {
    answer();
    setup(listening());
    const qr = await screen.findByTestId("pairing-qr");
    expect(qr.getAttribute("src")).toBe(
      `data:image/svg+xml;charset=utf-8,${encodeURIComponent(iphonePairing().qrSvg)}`,
    );
    const payload = JSON.parse(iphonePairing().payload) as Record<string, unknown>;
    expect(payload).toEqual({
      v: 1,
      name: "DESKTOP-1",
      h: "desktop-1.local",
      ip: ["192.168.1.20"],
      p: 47800,
      t: TEST_TOKEN,
    });
    expect(screen.getByTestId("pairing-details")).toHaveTextContent(
      "DESKTOP-1, desktop-1.local, 192.168.1.20, port 47800",
    );
    expect(document.body.textContent).not.toContain(TEST_TOKEN);
    expect(screen.getByText(/Back Tap/)).toBeInTheDocument();
  });

  it("hides QR 2 once a phone uses the pairing, and can show it again", async () => {
    answer();
    const { rerender } = setup(listening());
    await screen.findByTestId("pairing-qr");
    rerender(listening({ lastContact: 1_000 }));
    expect(screen.queryByTestId("pairing-qr")).not.toBeInTheDocument();
    expect(screen.getByTestId("pairing-hidden")).toHaveTextContent("Paired.");
    fireEvent.click(screen.getByRole("button", { name: "Show the pairing code again" }));
    await screen.findByTestId("pairing-qr");
    expect(pairingFetches()).toBe(2);
    // A screenshot from the phone hides it again.
    rerender(
      listening({ lastContact: 2_000, lastReceived: { time: 2_000, phone: "Akila's iPhone" } }),
    );
    expect(screen.getByTestId("pairing-hidden")).toHaveTextContent(
      "Paired. Last screenshot from Akila's iPhone.",
    );
  });

  it("starts hidden when a phone is already paired", () => {
    answer();
    setup(listening({ lastContact: 5 }));
    expect(screen.getByTestId("pairing-hidden")).toBeInTheDocument();
    expect(pairingFetches()).toBe(0);
  });

  it("after a reset pairing, shows the new code", async () => {
    answer();
    const { rerender } = setup(listening({ lastContact: 5 }));
    expect(screen.getByTestId("pairing-hidden")).toBeInTheDocument();
    answer({ get_iphone_pairing: iphonePairing({ payload: '{"v":1,"t":"NEW"}' }) });
    rerender(listening({ lastContact: null }));
    await screen.findByTestId("pairing-qr");
    expect(pairingFetches()).toBe(1);
  });

  it("refetches when the port changes", async () => {
    answer();
    const { rerender } = setup(listening());
    await screen.findByTestId("pairing-qr");
    rerender(listening({ port: 47801 }));
    await waitFor(() => expect(pairingFetches()).toBe(2));
  });

  it("waiting, last received and a moved port", () => {
    answer();
    const { rerender } = setup(listening());
    expect(screen.getByTestId("iphone-state")).toHaveTextContent(
      "Waiting for a screenshot (port 47800)",
    );
    rerender(listening({ lastContact: 9, lastReceived: { time: 9, phone: "iPhone 14 Pro" } }));
    expect(screen.getByTestId("iphone-state")).toHaveTextContent(
      /Last received .* from iPhone 14 Pro/,
    );
    rerender(
      listening({
        port: 47801,
        lastContact: 9,
        message: "Port 47800 is in use, so ShotHop uses port 47801.",
      }),
    );
    expect(screen.getByTestId("iphone-state")).toHaveTextContent("ShotHop uses port 47801");
  });

  it("error: shows why and no steps", () => {
    answer();
    setup(
      iphoneStatus({
        state: "error",
        message: "Ports 47800 to 47819 are all in use. Pick another port in Settings.",
      }),
    );
    expect(screen.getByTestId("iphone-setup")).toHaveAttribute("data-state", "error");
    expect(screen.getByTestId("iphone-state")).toHaveTextContent("all in use");
    expect(screen.queryByText(/Install the shortcut/)).not.toBeInTheDocument();
  });

  it("shows a pairing error in plain English", async () => {
    answer({ get_iphone_pairing: new Error("Turn on Receive from iPhone first.") });
    setup(listening());
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Turn on Receive from iPhone first.",
    );
  });

  it("help link", () => {
    answer();
    const { onHelp } = setup(iphoneStatus(), false);
    fireEvent.click(screen.getByRole("button", { name: "iPhone not sending?" }));
    expect(onHelp).toHaveBeenCalledOnce();
  });
});
