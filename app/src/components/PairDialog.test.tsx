import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { PairDialog, type PairTab } from "./PairDialog";
import type { PairingStatus } from "@/lib/api";
import { phone } from "@/test/fixtures";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const qr = { payload: "WIFI:T:ADB;S:shothop-abc;P:pw;;", svg: "<svg></svg>" };

function answer(replies: Record<string, unknown>) {
  invoke.mockImplementation((command: string, args?: unknown) => {
    const reply = { cancel_pairing: {}, start_qr_pairing: qr, ...replies }[command];
    if (reply === undefined) return Promise.reject(`unexpected command ${command}`);
    return typeof reply === "function"
      ? (reply as (a: unknown) => unknown)(args)
      : Promise.resolve(reply);
  });
}

function dialog({
  tab = "qr",
  pairing = null,
  usb = null,
  onOpenChange = vi.fn(),
}: {
  tab?: PairTab;
  pairing?: PairingStatus | null;
  usb?: ReturnType<typeof phone> | null;
  onOpenChange?: (open: boolean) => void;
} = {}) {
  const view = render(
    <PairDialog
      open
      onOpenChange={onOpenChange}
      pairing={pairing}
      usbPhone={usb}
      initialTab={tab}
    />,
  );
  return { ...view, onOpenChange };
}

function calls(command: string) {
  return invoke.mock.calls.filter(([c]) => c === command);
}

describe("PairDialog", () => {
  beforeEach(() => {
    invoke.mockReset();
  });

  it("QR tab shows the code and the pairing progress", async () => {
    answer({});
    const view = dialog({
      pairing: { state: "waiting_for_scan", message: "On your phone, open Developer options" },
    });
    const img = await screen.findByTestId("qr-code");
    expect(img).toHaveAttribute("src", expect.stringContaining("data:image/svg+xml"));
    expect(img).toHaveAccessibleName("QR code for pairing your phone over Wi-Fi");
    expect(screen.getByTestId("pairing-status")).toHaveTextContent(
      "On your phone, open Developer options",
    );
    expect(calls("start_qr_pairing")).toHaveLength(1);

    view.rerender(
      <PairDialog
        open
        onOpenChange={view.onOpenChange}
        pairing={{ state: "connected", message: "Connected to SM S918B over Wi-Fi." }}
        usbPhone={null}
      />,
    );
    expect(screen.getByTestId("pairing-status")).toHaveAttribute("data-state", "connected");
  });

  it("QR timeout offers a new code", async () => {
    answer({});
    dialog({
      pairing: { state: "failed", message: "No phone scanned the QR code within 2 minutes." },
    });
    await screen.findByTestId("qr-code");
    expect(screen.getByTestId("pairing-status")).toHaveTextContent("2 minutes");
    fireEvent.click(screen.getByRole("button", { name: "Make a new code" }));
    await waitFor(() => expect(calls("start_qr_pairing")).toHaveLength(2));
  });

  it("shows why the QR code couldn't be made", async () => {
    answer({ start_qr_pairing: () => Promise.reject("couldn't make a random password") });
    dialog();
    expect(await screen.findByTestId("pair-error")).toHaveTextContent(
      "couldn't make a random password",
    );
  });

  it("closing cancels the pairing", async () => {
    answer({});
    const { onOpenChange } = dialog();
    await screen.findByTestId("qr-code");
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(onOpenChange).toHaveBeenCalledWith(false);
    expect(calls("cancel_pairing")).toHaveLength(1);
  });

  it("closing before the code arrives stops that pairing", async () => {
    let resolve: (v: unknown) => void = () => undefined;
    answer({
      start_qr_pairing: () =>
        new Promise((r) => {
          resolve = r;
        }),
    });
    const view = dialog();
    view.rerender(
      <PairDialog open={false} onOpenChange={view.onOpenChange} pairing={null} usbPhone={null} />,
    );
    await act(async () => resolve(qr));
    await waitFor(() => expect(calls("cancel_pairing")).toHaveLength(1));
  });

  it("pairing code: pairs and connects", async () => {
    let finish: (v: unknown) => void = () => undefined;
    answer({
      pair_with_code: () =>
        new Promise((resolve) => {
          finish = resolve;
        }),
    });
    dialog({ tab: "code", pairing: { state: "pairing", message: "Pairing with your phone..." } });
    expect(calls("start_qr_pairing")).toHaveLength(0);
    const pair = screen.getByRole("button", { name: "Pair" });
    expect(pair).toBeDisabled();
    fireEvent.change(screen.getByLabelText("IP address and port"), {
      target: { value: "192.168.1.20:37099" },
    });
    fireEvent.change(screen.getByLabelText("Wi-Fi pairing code"), { target: { value: "123456" } });
    fireEvent.click(pair);
    expect(await screen.findByTestId("pairing-status")).toHaveTextContent(
      "Pairing with your phone...",
    );
    expect(invoke).toHaveBeenCalledWith("pair_with_code", {
      address: "192.168.1.20:37099",
      code: "123456",
    });
    await act(async () => finish({ kind: "connected", name: "SM S918B" }));
    expect(screen.getByTestId("pair-done")).toHaveTextContent("Connected to SM S918B over Wi-Fi.");
  });

  it("pairing code: asks for the port when mDNS can't find it", async () => {
    answer({
      pair_with_code: { kind: "needs_connect_port", host: "192.168.1.20" },
      connect_wifi: "SM S918B",
    });
    dialog({ tab: "code" });
    fireEvent.change(screen.getByLabelText("IP address and port"), {
      target: { value: "192.168.1.20:37099" },
    });
    fireEvent.change(screen.getByLabelText("Wi-Fi pairing code"), { target: { value: "123456" } });
    fireEvent.click(screen.getByRole("button", { name: "Pair" }));
    const port = await screen.findByLabelText("Port");
    fireEvent.change(port, { target: { value: " 41235 " } });
    fireEvent.click(screen.getByRole("button", { name: "Connect" }));
    expect(await screen.findByTestId("pair-done")).toBeInTheDocument();
    expect(invoke).toHaveBeenCalledWith("connect_wifi", { address: "192.168.1.20:41235" });
  });

  it("pairing code: shows a wrong code", async () => {
    answer({
      pair_with_code: () =>
        Promise.reject(
          "Your phone didn't accept the pairing code. Check the 6 digits and try again.",
        ),
    });
    dialog({ tab: "code" });
    fireEvent.change(screen.getByLabelText("IP address and port"), {
      target: { value: "192.168.1.20:37099" },
    });
    fireEvent.change(screen.getByLabelText("Wi-Fi pairing code"), { target: { value: "000000" } });
    fireEvent.click(screen.getByRole("button", { name: "Pair" }));
    expect(await screen.findByTestId("pair-error")).toHaveTextContent("didn't accept");
    expect(screen.getByRole("button", { name: "Pair" })).toBeEnabled();
  });

  it("cable tab needs a USB phone", () => {
    answer({});
    dialog({ tab: "cable" });
    expect(screen.getByTestId("cable-needs-usb")).toHaveTextContent(
      "Plug your phone in with a USB cable first.",
    );
  });

  it("cable tab sets up Wi-Fi for the USB phone", async () => {
    answer({ setup_wifi_with_cable: "SM S918B" });
    dialog({ tab: "cable", usb: phone() });
    fireEvent.click(screen.getByRole("button", { name: "Set up Wi-Fi for SM S918B" }));
    expect(await screen.findByTestId("pair-done")).toHaveTextContent("You can unplug the cable.");
    expect(invoke).toHaveBeenCalledWith("setup_wifi_with_cable", { serial: "R5CT1234ABC" });
  });

  it("cable tab shows a failure", async () => {
    answer({
      setup_wifi_with_cable: () => Promise.reject("Your phone doesn't seem to be on Wi-Fi."),
    });
    dialog({ tab: "cable", usb: phone() });
    fireEvent.click(screen.getByRole("button", { name: "Set up Wi-Fi for SM S918B" }));
    expect(await screen.findByTestId("pair-error")).toHaveTextContent(
      "doesn't seem to be on Wi-Fi",
    );
  });
});
