import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";
import type { DeviceStatus } from "@/lib/api";
import { connected, phone, status } from "@/test/fixtures";

const invoke = vi.hoisted(() => vi.fn());
const listen = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen }));

type Handler = (event: { payload: DeviceStatus }) => void;

const samsung = phone();
const huawei = phone({ serial: "HW1", model: "ELS NX9" });
const twoPhones = status({
  state: "connected",
  devices: [samsung, huawei],
  active: samsung,
  message: "Connected to SM S918B over USB.",
});

let handler: Handler | undefined;
const unlisten = vi.fn();

/** Answers each command; a function value is called with the command's arguments. */
function answer(replies: Record<string, unknown>) {
  invoke.mockImplementation((command: string, args?: unknown) => {
    if (!(command in replies)) return Promise.reject(`unexpected command ${command}`);
    const reply = replies[command];
    return typeof reply === "function" ? reply(args) : Promise.resolve(reply);
  });
}

function emit(payload: DeviceStatus) {
  act(() => handler?.({ payload }));
}

const version = { adb: "1.0.41", platformTools: "37.0.3-16887417" };

describe("App", () => {
  beforeEach(() => {
    invoke.mockReset();
    listen.mockReset();
    unlisten.mockReset();
    handler = undefined;
    listen.mockImplementation((_event: string, h: Handler) => {
      handler = h;
      return Promise.resolve(unlisten);
    });
  });

  it("renders the adb version", async () => {
    answer({ adb_version: version, get_status: status() });
    render(<App />);
    expect(await screen.findByTestId("adb-version")).toHaveTextContent(
      "1.0.41 (Platform-Tools 37.0.3-16887417)",
    );
  });

  it("renders the version without a Platform-Tools release", async () => {
    answer({ adb_version: { adb: "1.0.39", platformTools: null }, get_status: status() });
    render(<App />);
    expect(await screen.findByTestId("adb-version")).toHaveTextContent(/^1\.0\.39$/);
  });

  it("shows the error when adb can't run", async () => {
    answer({
      adb_version: () => Promise.reject("could not start the bundled adb: not found"),
      get_status: status(),
    });
    render(<App />);
    expect(
      await screen.findByText("Could not run adb: could not start the bundled adb: not found"),
    ).toBeInTheDocument();
  });

  it("starts from get_status and follows device-status events", async () => {
    answer({ adb_version: version, get_status: status() });
    render(<App />);

    expect(await screen.findByText("No phone connected")).toBeInTheDocument();
    expect(listen).toHaveBeenCalledWith("device-status", expect.any(Function));

    emit(connected());
    expect(screen.getByTestId("status-card")).toHaveAttribute("data-state", "connected");
    expect(screen.getByTestId("status-title")).toHaveTextContent("SM S918B");

    emit(status());
    expect(screen.getByTestId("status-card")).toHaveAttribute("data-state", "waiting");
  });

  it("ignores a get_status reply that arrives after a newer event", async () => {
    let reply: (s: DeviceStatus) => void = () => {};
    answer({
      adb_version: version,
      get_status: () => new Promise<DeviceStatus>((resolve) => (reply = resolve)),
    });
    render(<App />);
    await waitFor(() => expect(handler).toBeDefined());

    emit(connected());
    await act(async () => reply(status()));

    expect(screen.getByTestId("status-card")).toHaveAttribute("data-state", "connected");
  });

  it("hides the picker with one phone", async () => {
    answer({ adb_version: version, get_status: connected() });
    render(<App />);
    expect(await screen.findByText("SM S918B")).toBeInTheDocument();
    expect(screen.queryByLabelText("Phone to use")).not.toBeInTheDocument();
  });

  it("shows the picker with two phones and selects the chosen one", async () => {
    const select = vi.fn((args: { serial: string }) =>
      Promise.resolve({
        ...twoPhones,
        active: args.serial === huawei.serial ? huawei : samsung,
        message: "Connected to ELS NX9 over USB.",
      }),
    );
    answer({ adb_version: version, get_status: twoPhones, select_device: select });
    render(<App />);

    const picker = await screen.findByLabelText("Phone to use");
    expect(picker).toHaveValue(samsung.serial);

    fireEvent.change(picker, { target: { value: huawei.serial } });

    await waitFor(() => expect(screen.getByTestId("status-title")).toHaveTextContent("ELS NX9"));
    expect(select).toHaveBeenCalledWith({ serial: huawei.serial });
    expect(screen.getByLabelText("Phone to use")).toHaveValue(huawei.serial);
  });

  it("shows why a selection failed", async () => {
    answer({
      adb_version: version,
      get_status: twoPhones,
      select_device: () => Promise.reject("that phone (HW1) is no longer connected"),
    });
    render(<App />);

    fireEvent.change(await screen.findByLabelText("Phone to use"), {
      target: { value: huawei.serial },
    });

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "that phone (HW1) is no longer connected",
    );

    // The next status from the core clears the stale error.
    emit(connected());
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("stops listening when unmounted", async () => {
    answer({ adb_version: version, get_status: status() });
    const { unmount } = render(<App />);
    await screen.findByText("No phone connected");
    unmount();
    expect(unlisten).toHaveBeenCalled();
  });
});
