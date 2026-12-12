//! Parsing of `adb devices -l` output.

use serde::Serialize;

use super::AdbError;

/// Whether adb can use a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceState {
    /// Ready to use.
    Device,
    /// The phone hasn't accepted this PC's key yet ("Allow USB debugging?").
    Unauthorized,
    /// Connected but not usable (offline, or booted into recovery, sideload or the bootloader).
    Offline,
}

/// How the phone is connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Transport {
    Usb,
    Wifi,
}

/// One line of `adb devices -l`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub serial: String,
    pub state: DeviceState,
    pub transport: Transport,
    /// Model name with adb's underscores turned back into spaces, for example `SM S918B`.
    /// adb only reports it for authorized devices.
    pub model: Option<String>,
    /// Product code, for example `dm3qxxx`.
    pub product: Option<String>,
}

impl Device {
    /// The name the UI shows: the model, or a generic name before the phone is authorized.
    pub fn display_name(&self) -> &str {
        self.model.as_deref().unwrap_or("your phone")
    }
}

const HEADER: &str = "List of devices attached";

/// Parses the output of `adb devices -l`.
///
/// Lines that aren't device lines (daemon start-up notices, warnings, garbage)
/// are skipped. Output without the `List of devices attached` header is an
/// error, so a failed call is never mistaken for "no phones".
pub fn parse_devices(output: &str) -> Result<Vec<Device>, AdbError> {
    let mut lines = output.lines().map(str::trim);
    if !lines.by_ref().any(|line| line == HEADER) {
        let first = output.lines().next().unwrap_or("").trim();
        return Err(AdbError::Parse(format!(
            "no device list in `adb devices` output (first line: {first:?})"
        )));
    }
    Ok(lines.filter_map(parse_line).collect())
}

fn parse_line(line: &str) -> Option<Device> {
    let mut tokens = line.split_whitespace();
    let serial = tokens.next()?;
    let state = parse_state(tokens.next()?)?;
    let mut model = None;
    let mut product = None;
    for token in tokens {
        if let Some(value) = token.strip_prefix("model:") {
            model = Some(value.replace('_', " ")).filter(|m| !m.trim().is_empty());
        } else if let Some(value) = token.strip_prefix("product:") {
            product = Some(value.to_owned()).filter(|p| !p.is_empty());
        }
    }
    Some(Device {
        serial: serial.to_owned(),
        state,
        transport: transport_of(serial),
        model,
        product,
    })
}

/// Maps adb's state word. Unknown words mean the line isn't a device line.
fn parse_state(word: &str) -> Option<DeviceState> {
    match word {
        "device" => Some(DeviceState::Device),
        "unauthorized" | "authorizing" => Some(DeviceState::Unauthorized),
        "offline" | "connecting" | "recovery" | "rescue" | "sideload" | "bootloader" | "host"
        | "no" => Some(DeviceState::Offline),
        _ => None,
    }
}

/// The phone's hardware serial inside an mDNS service name such as
/// `adb-R5CT1234ABC-AbCdEf._adb-tls-connect._tcp` (the instance name is
/// `adb-<serial>-<random>`). `None` for other serials.
pub fn serial_in_mdns_name(name: &str) -> Option<&str> {
    let instance = name.split("._adb").next().unwrap_or(name);
    let rest = instance.strip_prefix("adb-")?;
    let (serial, random) = rest.rsplit_once('-')?;
    (!serial.is_empty() && !random.is_empty()).then_some(serial)
}

/// Wi-Fi serials are `host:port` (`192.168.1.20:5555`, `[fe80::1]:5555`) or
/// mDNS names (`adb-R58M12345-AbCdEf._adb-tls-connect._tcp`). Everything else
/// (USB serials, `emulator-5554`) is treated as USB.
fn transport_of(serial: &str) -> Transport {
    if serial.contains("._adb-tls-connect._tcp") || serial.contains("._adb._tcp") {
        return Transport::Wifi;
    }
    match serial.rsplit_once(':') {
        Some((host, port))
            if !host.is_empty() && !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) =>
        {
            Transport::Wifi
        }
        _ => Transport::Usb,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(out: &str) -> Vec<Device> {
        parse_devices(out).unwrap()
    }

    #[test]
    fn samsung_over_usb() {
        let out = "List of devices attached\r\n\
                   R5CT1234ABC            device product:dm3qxxx model:SM_S918B device:dm3q transport_id:1\r\n\r\n";
        assert_eq!(
            parse(out),
            vec![Device {
                serial: "R5CT1234ABC".into(),
                state: DeviceState::Device,
                transport: Transport::Usb,
                model: Some("SM S918B".into()),
                product: Some("dm3qxxx".into()),
            }]
        );
    }

    #[test]
    fn huawei_over_usb_with_usb_path() {
        let out = "List of devices attached\n\
                   7HX5T19A27004321       device usb:1-4 product:ELS-NX9 model:ELS_NX9 device:HWELS transport_id:3\n";
        let devices = parse(out);
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].model.as_deref(), Some("ELS NX9"));
        assert_eq!(devices[0].product.as_deref(), Some("ELS-NX9"));
        assert_eq!(devices[0].transport, Transport::Usb);
        assert_eq!(devices[0].display_name(), "ELS NX9");
    }

    #[test]
    fn unauthorized_has_no_model() {
        let out = "List of devices attached\n\
                   R5CT1234ABC            unauthorized usb:1-1 transport_id:2\n";
        let d = &parse(out)[0];
        assert_eq!(d.state, DeviceState::Unauthorized);
        assert_eq!(d.model, None);
        assert_eq!(d.product, None);
        assert_eq!(d.display_name(), "your phone");
    }

    #[test]
    fn authorizing_counts_as_unauthorized() {
        let d = &parse("List of devices attached\nABC123 authorizing transport_id:2\n")[0];
        assert_eq!(d.state, DeviceState::Unauthorized);
    }

    #[test]
    fn offline_and_other_unusable_states() {
        let out = "List of devices attached\n\
                   AAA offline transport_id:4\n\
                   BBB recovery product:x model:Y transport_id:5\n\
                   CCC sideload\n\
                   DDD bootloader\n\
                   EEE connecting\n\
                   FFF no permissions (missing udev rules?); see [http://developer.android.com/tools/device.html]\n";
        let devices = parse(out);
        assert_eq!(devices.len(), 6);
        assert!(devices.iter().all(|d| d.state == DeviceState::Offline));
        assert_eq!(devices[5].serial, "FFF");
    }

    #[test]
    fn wifi_serials() {
        let out = "List of devices attached\n\
                   192.168.1.20:5555      device product:dm3qxxx model:SM_S918B device:dm3q transport_id:6\n\
                   adb-R5CT1234ABC-AbCdEf._adb-tls-connect._tcp device product:dm3qxxx model:SM_S918B device:dm3q transport_id:7\n\
                   [fe80::1c2a:3bff:fe4d:5e6f]:41235 device model:Pixel_8 transport_id:8\n\
                   adb-XYZ._adb._tcp offline\n";
        let devices = parse(out);
        assert_eq!(devices.len(), 4);
        assert!(
            devices.iter().all(|d| d.transport == Transport::Wifi),
            "{devices:?}"
        );
    }

    #[test]
    fn usb_like_serials_stay_usb() {
        assert_eq!(transport_of("R5CT1234ABC"), Transport::Usb);
        assert_eq!(transport_of("emulator-5554"), Transport::Usb);
        assert_eq!(transport_of("odd:serial"), Transport::Usb);
        assert_eq!(transport_of(":5555"), Transport::Usb);
        assert_eq!(transport_of("host:"), Transport::Usb);
    }

    #[test]
    fn serial_inside_mdns_names() {
        assert_eq!(
            serial_in_mdns_name("adb-R5CT1234ABC-AbCdEf._adb-tls-connect._tcp"),
            Some("R5CT1234ABC")
        );
        assert_eq!(serial_in_mdns_name("adb-HW-1-2X3y4Z"), Some("HW-1"));
        assert_eq!(
            serial_in_mdns_name("studio-abc._adb-tls-pairing._tcp"),
            None
        );
        assert_eq!(serial_in_mdns_name("adb--x"), None);
        assert_eq!(serial_in_mdns_name("192.168.1.2:5555"), None);
    }

    #[test]
    fn empty_list() {
        assert_eq!(parse("List of devices attached\r\n\r\n"), vec![]);
    }

    #[test]
    fn two_phones_keep_adb_order() {
        let out = "List of devices attached\n\
                   192.168.1.20:5555 device model:Pixel_8 transport_id:2\n\
                   R5CT1234ABC device model:SM_S918B transport_id:1\n";
        let serials: Vec<_> = parse(out).into_iter().map(|d| d.serial).collect();
        assert_eq!(serials, ["192.168.1.20:5555", "R5CT1234ABC"]);
    }

    #[test]
    fn skips_daemon_notices_and_garbage_lines() {
        let out = "* daemon not running; starting now at tcp:5037\n\
                   * daemon started successfully\n\
                   adb server version (40) doesn't match this client (41); killing...\n\
                   List of devices attached\n\
                   adb: warning: something odd\n\
                   error: protocol fault (couldn't read status): connection reset\n\
                   lonelytoken\n\
                   \u{0}\u{1}garbage\tbytes\n\
                   R5CT1234ABC device model:SM_S918B transport_id:1\n\
                   \n";
        let devices = parse(out);
        assert_eq!(devices.len(), 1, "{devices:?}");
        assert_eq!(devices[0].serial, "R5CT1234ABC");
    }

    #[test]
    fn empty_model_is_none() {
        let d = &parse("List of devices attached\nABC device model: product: transport_id:1\n")[0];
        assert_eq!(d.model, None);
        assert_eq!(d.product, None);
    }

    #[test]
    fn output_without_header_is_an_error() {
        for out in ["", "error: cannot connect to daemon\n", "garbage\n"] {
            let err = parse_devices(out).unwrap_err();
            assert!(matches!(err, AdbError::Parse(_)), "{out:?}: {err:?}");
        }
    }

    #[test]
    fn serializes_for_the_ui() {
        let d =
            &parse("List of devices attached\n192.168.1.20:5555 device product:p model:Pixel_8\n")
                [0];
        assert_eq!(
            serde_json::to_string(d).unwrap(),
            r#"{"serial":"192.168.1.20:5555","state":"device","transport":"wifi","model":"Pixel 8","product":"p"}"#
        );
    }
}
