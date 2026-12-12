import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ConnectionButton } from "./ConnectionButton";
import { connectionAction } from "@/lib/connection";
import { connected, phone, savedPhone, status, wifiStatus } from "@/test/fixtures";

const wifiPhone = phone({ serial: "192.168.1.20:41235", transport: "wifi" });

describe("connectionAction", () => {
  it("nothing until both statuses are known", () => {
    expect(connectionAction(null, wifiStatus())).toBeNull();
    expect(connectionAction(status(), null)).toBeNull();
  });

  it("USB phones get no button", () => {
    expect(connectionAction(connected(), wifiStatus({ savedPhones: [savedPhone()] }))).toBeNull();
  });

  it("a Wi-Fi phone can be disconnected", () => {
    expect(connectionAction(connected(wifiPhone), wifiStatus({ mode: "wifi" }))).toEqual({
      kind: "disconnect",
      label: "Disconnect Wi-Fi",
    });
  });

  it("reconnecting can be stopped", () => {
    expect(connectionAction(status({ state: "reconnecting" }), wifiStatus())).toEqual({
      kind: "disconnect",
      label: "Stop reconnecting",
    });
  });

  it("offers the current (else the last) saved phone when nothing is connected", () => {
    const other = savedPhone({ id: "B", model: "ELS NX9" });
    expect(
      connectionAction(
        status(),
        wifiStatus({ savedPhones: [savedPhone(), other], currentPhone: "B" }),
      ),
    ).toEqual({ kind: "connect", label: "Connect to ELS NX9", phoneId: "B" });
    expect(connectionAction(status(), wifiStatus({ savedPhones: [savedPhone()] }))).toEqual({
      kind: "connect",
      label: "Connect to SM S918B",
      phoneId: "R5CT1234ABC",
    });
    expect(connectionAction(status(), wifiStatus())).toBeNull();
  });
});

describe("ConnectionButton", () => {
  it("renders nothing without an action", () => {
    const { container } = render(
      <ConnectionButton action={null} busy={false} onConnect={() => {}} onDisconnect={() => {}} />,
    );
    expect(container).toBeEmptyDOMElement();
  });

  it("connects and disconnects", () => {
    const onConnect = vi.fn();
    const onDisconnect = vi.fn();
    const { rerender } = render(
      <ConnectionButton
        action={{ kind: "connect", label: "Connect to SM S918B", phoneId: "A" }}
        busy={false}
        onConnect={onConnect}
        onDisconnect={onDisconnect}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Connect to SM S918B" }));
    expect(onConnect).toHaveBeenCalledWith("A");

    rerender(
      <ConnectionButton
        action={{ kind: "disconnect", label: "Disconnect Wi-Fi" }}
        busy={false}
        onConnect={onConnect}
        onDisconnect={onDisconnect}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Disconnect Wi-Fi" }));
    expect(onDisconnect).toHaveBeenCalled();
  });

  it("is disabled while busy", () => {
    render(
      <ConnectionButton
        action={{ kind: "disconnect", label: "Disconnect Wi-Fi" }}
        busy
        onConnect={() => {}}
        onDisconnect={() => {}}
      />,
    );
    expect(screen.getByRole("button", { name: "Disconnect Wi-Fi" })).toBeDisabled();
  });
});
