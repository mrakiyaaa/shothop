import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { StatusCard } from "./StatusCard";
import { connected, phone, status } from "@/test/fixtures";

function card() {
  return screen.getByTestId("status-card");
}

describe("StatusCard", () => {
  it("shows a loading state before the first status", () => {
    render(<StatusCard status={null} />);
    expect(card()).toHaveAttribute("data-state", "loading");
    expect(screen.getByRole("status")).toHaveTextContent("Looking for your phone...");
    expect(screen.queryByTestId("transport")).not.toBeInTheDocument();
  });

  it("waiting: no phone connected", () => {
    render(<StatusCard status={status()} />);
    expect(card()).toHaveAttribute("data-state", "waiting");
    expect(screen.getByTestId("status-title")).toHaveTextContent("No phone connected");
    expect(screen.getByRole("status")).toHaveTextContent(
      "Plug in your phone with a USB cable and turn on USB debugging.",
    );
    expect(screen.queryByTestId("transport")).not.toBeInTheDocument();
  });

  it("waiting: a phone that isn't responding", () => {
    const offline = phone({ state: "offline", model: null });
    render(
      <StatusCard
        status={status({
          devices: [offline],
          active: offline,
          message:
            "Your phone isn't responding. Unlock it, or unplug the cable and plug it back in.",
        })}
      />,
    );
    expect(card()).toHaveAttribute("data-state", "waiting");
    expect(screen.getByTestId("status-title")).toHaveTextContent("Your phone");
    expect(screen.getByTestId("transport")).toHaveTextContent("USB");
  });

  it("needs_authorization: asks the user to tap Allow", () => {
    const pending = phone({ state: "unauthorized", model: null });
    render(
      <StatusCard
        status={status({
          state: "needs_authorization",
          devices: [pending],
          active: pending,
          message: "Unlock your phone and tap Allow when it asks to allow USB debugging.",
        })}
      />,
    );
    expect(card()).toHaveAttribute("data-state", "needs_authorization");
    expect(screen.getByTestId("status-title")).toHaveTextContent("Waiting for you to tap Allow");
    expect(screen.getByRole("status")).toHaveTextContent("tap Allow");
  });

  it("connected over USB: shows the model and USB", () => {
    render(<StatusCard status={connected()} />);
    expect(card()).toHaveAttribute("data-state", "connected");
    expect(screen.getByTestId("status-title")).toHaveTextContent("SM S918B");
    expect(screen.getByTestId("transport")).toHaveTextContent("USB");
    expect(screen.getByRole("status")).toHaveTextContent("Connected to SM S918B over USB.");
  });

  it("connected over Wi-Fi: shows Wi-Fi", () => {
    render(
      <StatusCard
        status={connected(
          phone({ serial: "192.168.1.20:5555", transport: "wifi", model: "Pixel 8" }),
        )}
      />,
    );
    expect(screen.getByTestId("status-title")).toHaveTextContent("Pixel 8");
    expect(screen.getByTestId("transport")).toHaveTextContent("Wi-Fi");
  });

  it("error: explains that adb isn't responding", () => {
    render(
      <StatusCard
        status={status({
          state: "error",
          message: "ShotHop can't reach adb (adb did not finish within 15 s). Trying again...",
        })}
      />,
    );
    expect(card()).toHaveAttribute("data-state", "error");
    expect(screen.getByTestId("status-title")).toHaveTextContent("adb isn't responding");
    expect(screen.getByRole("status")).toHaveTextContent("Trying again...");
  });

  it("reconnecting: a Wi-Fi phone dropped", () => {
    render(
      <StatusCard
        status={status({
          state: "reconnecting",
          message: "Reconnecting to SM S918B over Wi-Fi...",
        })}
      />,
    );
    expect(card()).toHaveAttribute("data-state", "reconnecting");
    expect(screen.getByTestId("status-title")).toHaveTextContent("Reconnecting...");
    expect(screen.getByRole("status")).toHaveTextContent("Reconnecting to SM S918B over Wi-Fi...");
  });

  it("connected over Wi-Fi shows the Wi-Fi badge", () => {
    render(
      <StatusCard status={connected(phone({ serial: "192.168.1.20:5555", transport: "wifi" }))} />,
    );
    expect(screen.getByTestId("transport")).toHaveTextContent("Wi-Fi");
    expect(screen.getByRole("status")).toHaveTextContent("Connected to SM S918B over Wi-Fi.");
  });

  it("shows the buttons it's given under the message", () => {
    render(
      <StatusCard status={status()}>
        <button type="button">Connect to SM S918B</button>
      </StatusCard>,
    );
    expect(screen.getByRole("button", { name: "Connect to SM S918B" })).toBeInTheDocument();
  });
});
