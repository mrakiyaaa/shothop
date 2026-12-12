import { useId } from "react";
import { type Device, deviceName, transportLabel } from "@/lib/api";

function optionLabel(device: Device): string {
  const base = `${deviceName(device)} (${transportLabel(device.transport)})`;
  if (device.state === "unauthorized") return `${base}, needs Allow`;
  if (device.state === "offline") return `${base}, not responding`;
  return base;
}

interface DevicePickerProps {
  devices: Device[];
  activeSerial: string | null;
  onSelect: (serial: string) => void;
}

/** Lets the user choose the active phone when more than one is connected. */
export function DevicePicker({ devices, activeSerial, onSelect }: DevicePickerProps) {
  const id = useId();
  return (
    <div className="space-y-1.5">
      <label htmlFor={id} className="text-sm font-medium">
        Phone to use
      </label>
      <select
        id={id}
        value={activeSerial ?? ""}
        onChange={(e) => onSelect(e.target.value)}
        className="h-9 w-full rounded-lg border border-input bg-background px-3 text-sm outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50"
      >
        {activeSerial === null && (
          <option value="" disabled>
            Choose a phone
          </option>
        )}
        {devices.map((device) => (
          <option key={device.serial} value={device.serial}>
            {optionLabel(device)}
          </option>
        ))}
      </select>
    </div>
  );
}
