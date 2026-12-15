import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import {
  type IphoneSettingsView,
  type LogExportView,
  SettingsScreen,
  type UpdatesView,
} from "./SettingsScreen";
import type { SettingsView, UpdateStatus } from "@/lib/api";
import { appSettings, settingsView } from "@/test/fixtures";

function setup(
  view: SettingsView | null = settingsView(),
  extra: {
    error?: string;
    saving?: boolean;
    logExport?: Partial<LogExportView>;
    updates?: Partial<UpdatesView>;
    iphone?: Partial<IphoneSettingsView>;
    focus?: "about";
  } = {},
) {
  const onIphoneSetup = vi.fn();
  const onIphoneReset = vi.fn();
  const onCheck = vi.fn();
  const onUpdate = vi.fn();
  const onRestart = vi.fn();
  const onSkip = vi.fn();
  const onOpenPage = vi.fn();
  const onSave = vi.fn();
  const onChooseFolder = vi.fn();
  const onBack = vi.fn();
  const onRunSetup = vi.fn();
  const onHelp = vi.fn();
  const onExportLogs = vi.fn();
  render(
    <SettingsScreen
      view={view}
      error={extra.error ?? null}
      saving={extra.saving ?? false}
      onSave={onSave}
      onChooseFolder={onChooseFolder}
      onBack={onBack}
      onRunSetup={onRunSetup}
      onHelp={onHelp}
      onExportLogs={onExportLogs}
      logExport={{ busy: false, savedTo: null, error: null, ...extra.logExport }}
      updates={{
        status: updateStatus(),
        error: null,
        onCheck,
        onUpdate,
        onRestart,
        onSkip,
        onOpenPage,
        ...extra.updates,
      }}
      iphone={{
        summary: "Off",
        actualPort: null,
        resetting: false,
        error: null,
        onSetup: onIphoneSetup,
        onReset: onIphoneReset,
        ...extra.iphone,
      }}
      focus={extra.focus}
    />,
  );
  return {
    onIphoneSetup,
    onIphoneReset,
    onSave,
    onChooseFolder,
    onBack,
    onRunSetup,
    onHelp,
    onExportLogs,
    onCheck,
    onUpdate,
    onRestart,
    onSkip,
    onOpenPage,
  };
}

function updateStatus(state: Partial<UpdateStatus> = {}): UpdateStatus {
  return {
    state: "idle",
    currentVersion: "0.1.0-beta.1",
    dismissed: false,
    skipped: false,
    autoCheck: true,
    ...state,
  } as UpdateStatus;
}

describe("SettingsScreen updates", () => {
  it("shows the version and checks on request", () => {
    const { onCheck } = setup();
    expect(screen.getByTestId("app-version")).toHaveTextContent("ShotHop 0.1.0-beta.1");
    fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    expect(onCheck).toHaveBeenCalledOnce();
  });

  it("turns automatic checks off", () => {
    const { onSave } = setup();
    fireEvent.click(screen.getByRole("switch", { name: /Check for updates automatically/ }));
    expect(onSave).toHaveBeenCalledWith(appSettings({ checkUpdates: false }));
  });

  it("shows checking, up to date and errors", () => {
    setup(settingsView(), { updates: { status: updateStatus({ state: "checking" }) } });
    expect(screen.getByRole("button", { name: "Checking..." })).toBeDisabled();
    cleanup();
    setup(settingsView(), { updates: { status: updateStatus({ state: "upToDate" }) } });
    expect(screen.getByTestId("up-to-date")).toHaveTextContent("You're up to date.");
    cleanup();
    setup(settingsView(), {
      updates: { status: updateStatus({ state: "error", message: "Couldn't reach GitHub." }) },
    });
    expect(screen.getByTestId("update-error")).toHaveTextContent("Couldn't reach GitHub.");
  });

  it("offers an available update even after Later, and downloads only on request", () => {
    const update = { version: "0.2.0", notes: "- Faster", critical: null };
    const { onUpdate, onOpenPage } = setup(settingsView(), {
      updates: { status: updateStatus({ state: "available", update, dismissed: true }) },
    });
    expect(screen.getByText("ShotHop 0.2.0 is available")).toBeInTheDocument();
    expect(onUpdate).not.toHaveBeenCalled();
    expect(screen.queryByRole("button", { name: "Later" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "What's new" }));
    fireEvent.click(screen.getByRole("button", { name: "Release page" }));
    expect(onOpenPage).toHaveBeenCalledWith("0.2.0");
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    fireEvent.click(screen.getByRole("button", { name: "Update now" }));
    expect(onUpdate).toHaveBeenCalledOnce();
  });

  it("offers Restart now and Try again too", () => {
    const update = { version: "0.2.0", notes: "", critical: null };
    const { onRestart } = setup(settingsView(), {
      updates: { status: updateStatus({ state: "ready", update }) },
    });
    fireEvent.click(screen.getByRole("button", { name: "Restart now" }));
    expect(onRestart).toHaveBeenCalledOnce();
    cleanup();
    const { onUpdate } = setup(settingsView(), {
      updates: { status: updateStatus({ state: "failed", update, message: "Stopped." }) },
    });
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(onUpdate).toHaveBeenCalledOnce();
  });

  it("scrolls to About when opened from the tray's Check for updates", () => {
    const scroll = vi.fn();
    const original = Element.prototype.scrollIntoView;
    Element.prototype.scrollIntoView = scroll;
    try {
      setup(settingsView(), { focus: "about" });
      expect(scroll).toHaveBeenCalledOnce();
      expect(screen.getByRole("heading", { name: "About" })).toBeInTheDocument();
      cleanup();
      scroll.mockClear();
      setup(settingsView());
      expect(scroll).not.toHaveBeenCalled();
    } finally {
      Element.prototype.scrollIntoView = original;
    }
  });
});

describe("SettingsScreen", () => {
  it("shows loading, then a load error", () => {
    setup(null);
    expect(screen.getByText("Loading settings...")).toBeInTheDocument();
  });

  it("shows why the settings couldn't load", () => {
    setup(null, { error: "unexpected command get_settings" });
    expect(screen.getByRole("alert")).toHaveTextContent("unexpected command get_settings");
  });

  it("shows every setting with its current value", () => {
    setup();
    expect(screen.getByRole("switch", { name: "Keep a copy of each screenshot" })).toBeChecked();
    expect(screen.getByRole("switch", { name: "Show a notification" })).toBeChecked();
    expect(screen.getByRole("switch", { name: "Play a sound" })).toBeChecked();
    expect(screen.getByRole("switch", { name: "Start with Windows" })).not.toBeChecked();
    expect(screen.getByRole("button", { name: "100%" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId("save-folder")).toHaveTextContent("C:\\Users\\Me\\Pictures\\ShotHop");
    // The default folder is in use: nothing to reset.
    expect(
      screen.queryByRole("button", { name: "Use the default folder" }),
    ).not.toBeInTheDocument();
  });

  it("each switch saves its own setting", () => {
    const { onSave } = setup();
    const cases: [string, Partial<ReturnType<typeof appSettings>>][] = [
      ["Keep a copy of each screenshot", { keepCopies: false }],
      ["Show a notification", { notifications: false }],
      ["Play a sound", { sound: false }],
      ["Start with Windows", { startWithWindows: true }],
    ];
    for (const [name, patch] of cases) {
      fireEvent.click(screen.getByRole("switch", { name }));
      expect(onSave).toHaveBeenLastCalledWith(appSettings(patch));
    }
  });

  it("picks the image size", () => {
    const { onSave } = setup();
    fireEvent.click(screen.getByRole("button", { name: "75%" }));
    expect(onSave).toHaveBeenLastCalledWith(appSettings({ imageScale: 75 }));
    // Choosing the size already in use saves nothing.
    fireEvent.click(screen.getByRole("button", { name: "100%" }));
    expect(onSave).toHaveBeenCalledTimes(1);
  });

  it("changes and resets the save folder", () => {
    const { onSave, onChooseFolder } = setup(settingsView({ saveFolder: "D:\\Shots" }));
    expect(screen.getByTestId("save-folder")).toHaveTextContent("D:\\Shots");
    fireEvent.click(screen.getByRole("button", { name: "Change folder..." }));
    expect(onChooseFolder).toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Use the default folder" }));
    expect(onSave).toHaveBeenLastCalledWith(appSettings({ saveFolder: null }));
  });

  it("hides the folder when copies are off", () => {
    setup(settingsView({ keepCopies: false }));
    expect(screen.queryByTestId("save-folder")).not.toBeInTheDocument();
  });

  it("adds and removes extra folders", () => {
    const { onSave } = setup(settingsView({ customFolders: ["/sdcard/A"] }));
    const input = screen.getByLabelText("Folder on the phone");
    const add = screen.getByRole("button", { name: "Add" });
    expect(add).toBeDisabled();
    fireEvent.change(input, { target: { value: "  /sdcard/B  " } });
    fireEvent.click(add);
    expect(onSave).toHaveBeenLastCalledWith(
      appSettings({ customFolders: ["/sdcard/A", "/sdcard/B"] }),
    );
    expect(input).toHaveValue("");

    fireEvent.click(screen.getByRole("button", { name: "Stop watching /sdcard/A" }));
    expect(onSave).toHaveBeenLastCalledWith(appSettings({ customFolders: [] }));
  });

  it("disables changes while saving and shows errors", () => {
    setup(settingsView(), { saving: true, error: "Can't watch that folder." });
    expect(screen.getByRole("switch", { name: "Play a sound" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "50%" })).toBeDisabled();
    expect(screen.getByTestId("settings-error")).toHaveTextContent("Can't watch that folder.");
  });

  it("goes back", () => {
    const { onBack } = setup();
    const back = screen.getByRole("button", { name: "Back" });
    expect(back).toHaveFocus();
    fireEvent.click(back);
    expect(onBack).toHaveBeenCalled();
  });

  it("turns the Wireless debugging reminder off and on", () => {
    const { onSave } = setup();
    const toggle = screen.getByRole("switch", { name: "Remind me to turn off Wireless debugging" });
    expect(toggle).toBeChecked();
    fireEvent.click(toggle);
    expect(onSave).toHaveBeenCalledWith(appSettings({ wifiReminder: false }));
  });

  it("runs setup again, opens help and exports logs", () => {
    const { onRunSetup, onHelp, onExportLogs } = setup();
    fireEvent.click(screen.getByRole("button", { name: "Run setup again" }));
    fireEvent.click(screen.getByRole("button", { name: "Troubleshooting" }));
    fireEvent.click(screen.getByRole("button", { name: "Export logs..." }));
    expect(onRunSetup).toHaveBeenCalledOnce();
    expect(onHelp).toHaveBeenCalledOnce();
    expect(onExportLogs).toHaveBeenCalledOnce();
  });

  it("shows export progress, where the zip went, and errors", () => {
    setup(settingsView(), { logExport: { busy: true } });
    expect(screen.getByRole("button", { name: "Exporting..." })).toBeDisabled();
    cleanup();
    setup(settingsView(), { logExport: { savedTo: "D:\\Bugs\\shothop-logs.zip" } });
    expect(screen.getByTestId("logs-saved")).toHaveTextContent(
      "Saved to D:\\Bugs\\shothop-logs.zip",
    );
    cleanup();
    setup(settingsView(), { logExport: { error: "Couldn't write the zip file." } });
    expect(screen.getByTestId("logs-error")).toHaveTextContent("Couldn't write the zip file.");
  });
});

describe("SettingsScreen: iPhone", () => {
  it("turns receiving from iPhone on and off", () => {
    const { onSave } = setup();
    fireEvent.click(screen.getByRole("switch", { name: "Receive from iPhone" }));
    expect(onSave).toHaveBeenCalledWith(appSettings({ iphoneReceiver: true }));
    cleanup();
    const second = setup(settingsView({ iphoneReceiver: true }));
    fireEvent.click(screen.getByRole("switch", { name: "Receive from iPhone" }));
    expect(second.onSave).toHaveBeenCalledWith(appSettings({ iphoneReceiver: false }));
  });

  it("shows the receiver's state", () => {
    setup(settingsView({ iphoneReceiver: true }), {
      iphone: { summary: "Waiting for a screenshot (port 47801)", actualPort: 47801 },
    });
    expect(screen.getByTestId("iphone-summary")).toHaveTextContent("port 47801");
    expect(screen.getByText(/next free port if 47800 is busy \(now 47801\)/)).toBeInTheDocument();
  });

  it("saves a valid port and refuses others", () => {
    const { onSave } = setup();
    const input = screen.getByLabelText("Port");
    const save = screen.getByRole("button", { name: "Save port" });
    expect(save).toBeDisabled();
    for (const bad of ["80", "70000", "abc", ""]) {
      fireEvent.change(input, { target: { value: bad } });
      expect(save).toBeDisabled();
      expect(screen.getByText("Pick a port from 1024 to 65535.")).toBeInTheDocument();
    }
    fireEvent.change(input, { target: { value: "47900" } });
    fireEvent.click(save);
    expect(onSave).toHaveBeenCalledWith(appSettings({ iphonePort: 47900 }));
  });

  it("opens iPhone setup and resets pairing after confirming", () => {
    const { onIphoneSetup, onIphoneReset } = setup();
    fireEvent.click(screen.getByRole("button", { name: "Set up iPhone..." }));
    expect(onIphoneSetup).toHaveBeenCalledOnce();
    fireEvent.click(screen.getByRole("button", { name: "Reset iPhone pairing..." }));
    expect(onIphoneReset).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Reset pairing" }));
    expect(onIphoneReset).toHaveBeenCalledOnce();
  });

  it("shows a failed reset", () => {
    setup(settingsView(), { iphone: { error: "Couldn't save the iPhone pairing." } });
    expect(screen.getByTestId("iphone-settings-error")).toHaveTextContent(
      "Couldn't save the iPhone pairing.",
    );
  });
});
