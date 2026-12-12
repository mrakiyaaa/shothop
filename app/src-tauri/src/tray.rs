//! The system tray icon (FR-18): a status icon, left-click opens the
//! window, and a menu with the status, Pause/Resume, the USB/Wi-Fi switch,
//! Pair new phone, Open window, Settings, Check for updates ("Update
//! available (1.2.0)" while one waits) and Quit.
//!
//! What the tray shows is worked out by [`tray_view`] from the latest
//! status events, so it's testable without a tray.

use image::{Rgba, RgbaImage};

use crate::adb::{ConnectionState, DeviceStatus};
use crate::wifi::ConnectionMode;

/// The four looks of the tray icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrayIconKind {
    /// A phone is ready: full colour, green dot.
    Connected,
    /// No phone yet (or waiting for Allow, or reconnecting): grey, no dot.
    Waiting,
    /// Copying is paused: full colour, amber dot.
    Paused,
    /// adb or copying failed: full colour, red dot.
    Error,
}

/// The latest status the tray knows about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayInputs {
    pub device: DeviceStatus,
    pub paused: bool,
    /// Copying screenshots has a problem right now.
    pub pipeline_error: bool,
    pub mode: ConnectionMode,
    /// A newer ShotHop waiting to be installed (not skipped).
    pub update: Option<String>,
}

impl Default for TrayInputs {
    fn default() -> Self {
        Self {
            device: DeviceStatus::starting(),
            paused: false,
            pipeline_error: false,
            mode: ConnectionMode::Usb,
            update: None,
        }
    }
}

/// Everything the tray shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayView {
    pub icon: TrayIconKind,
    /// Hover text.
    pub tooltip: String,
    /// The first (disabled) line of the menu.
    pub status_line: String,
    pub pause_label: &'static str,
    pub mode_label: &'static str,
    /// The mode the switch item changes to.
    pub switch_to: ConnectionMode,
    /// "Update available (1.2.0)" while one waits, else "Check for updates".
    pub update_label: String,
}

/// Windows cuts tray tooltips at 127 characters.
const TOOLTIP_MAX: usize = 127;

/// Works out what the tray shows. An error beats paused, paused beats
/// connected.
pub fn tray_view(inputs: &TrayInputs) -> TrayView {
    let device = &inputs.device;
    let phone = device.active.as_ref().map(|d| d.display_name().to_owned());
    let status_line = match device.state {
        ConnectionState::Connected => match &phone {
            Some(name) => format!("Connected to {name}"),
            None => "Connected".to_owned(),
        },
        ConnectionState::NeedsAuthorization => "Tap Allow on your phone".to_owned(),
        ConnectionState::Reconnecting => "Reconnecting...".to_owned(),
        ConnectionState::Error => "adb isn't responding".to_owned(),
        ConnectionState::Waiting => "No phone connected".to_owned(),
    };
    let icon = if device.state == ConnectionState::Error || inputs.pipeline_error {
        TrayIconKind::Error
    } else if inputs.paused {
        TrayIconKind::Paused
    } else if device.state == ConnectionState::Connected {
        TrayIconKind::Connected
    } else {
        TrayIconKind::Waiting
    };
    let detail = match icon {
        TrayIconKind::Paused => " (paused)",
        TrayIconKind::Error if device.state != ConnectionState::Error => {
            " (a screenshot couldn't be copied)"
        }
        _ => "",
    };
    let mut tooltip = format!("ShotHop: {status_line}{detail}");
    if tooltip.chars().count() > TOOLTIP_MAX {
        tooltip = tooltip.chars().take(TOOLTIP_MAX - 3).collect::<String>() + "...";
    }
    let (mode_label, switch_to) = match inputs.mode {
        ConnectionMode::Usb => ("Switch to Wi-Fi", ConnectionMode::Wifi),
        ConnectionMode::Wifi => ("Switch to USB", ConnectionMode::Usb),
    };
    TrayView {
        icon,
        tooltip,
        status_line,
        pause_label: if inputs.paused {
            "Resume copying"
        } else {
            "Pause copying"
        },
        mode_label,
        switch_to,
        update_label: match &inputs.update {
            Some(version) => format!("Update available ({version})"),
            None => "Check for updates".to_owned(),
        },
    }
}

/// The app icon the tray icons are drawn from.
const BASE_ICON: &[u8] = include_bytes!("../icons/32x32.png");

const GREEN: [u8; 3] = [16, 185, 129];
const AMBER: [u8; 3] = [245, 158, 11];
const RED: [u8; 3] = [220, 38, 38];

/// Draws the tray icon for `kind` (32 x 32 RGBA; Windows scales it to the
/// tray size). Returns `None` only if the bundled icon can't be read.
pub fn render_icon(kind: TrayIconKind) -> Option<RgbaImage> {
    let mut img = image::load_from_memory(BASE_ICON).ok()?.into_rgba8();
    let dot = match kind {
        TrayIconKind::Connected => Some(GREEN),
        TrayIconKind::Paused => Some(AMBER),
        TrayIconKind::Error => Some(RED),
        TrayIconKind::Waiting => None,
    };
    match dot {
        None => {
            // Grey and a little faded: "nothing happening yet".
            for px in img.pixels_mut() {
                let [r, g, b, a] = px.0;
                let grey =
                    ((u32::from(r) * 30 + u32::from(g) * 59 + u32::from(b) * 11) / 100) as u8;
                *px = Rgba([grey, grey, grey, (u32::from(a) * 3 / 4) as u8]);
            }
        }
        Some(colour) => draw_dot(&mut img, colour),
    }
    Some(img)
}

/// A filled dot in the bottom-right corner, with a transparent gap around
/// it so it reads on light and dark taskbars.
fn draw_dot(img: &mut RgbaImage, [r, g, b]: [u8; 3]) {
    let size = img.width().min(img.height()) as f32;
    let radius = size * 0.22;
    let gap = size * 0.07;
    let centre = size - radius - 0.5;
    for y in 0..img.height() {
        for x in 0..img.width() {
            let dx = x as f32 + 0.5 - centre;
            let dy = y as f32 + 0.5 - centre;
            let d = (dx * dx + dy * dy).sqrt();
            let px = img.get_pixel_mut(x, y);
            if d <= radius - 0.5 {
                *px = Rgba([r, g, b, 255]);
            } else if d <= radius + 0.5 {
                // Anti-aliased edge.
                let cover = radius + 0.5 - d;
                *px = Rgba([r, g, b, (cover * 255.0) as u8]);
            } else if d <= radius + gap {
                *px = Rgba([0, 0, 0, 0]);
            }
        }
    }
}

/// Menu item ids.
pub mod ids {
    pub const STATUS: &str = "status";
    pub const PAUSE: &str = "pause";
    pub const MODE: &str = "mode";
    pub const PAIR: &str = "pair";
    pub const OPEN: &str = "open";
    pub const SETTINGS: &str = "settings";
    pub const UPDATE: &str = "update";
    pub const QUIT: &str = "quit";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adb::{Device, DeviceState, Transport};

    fn connected() -> DeviceStatus {
        let phone = Device {
            serial: "R5CT".into(),
            state: DeviceState::Device,
            transport: Transport::Usb,
            model: Some("SM S918B".into()),
            product: None,
        };
        DeviceStatus::from_devices(vec![phone], None)
    }

    fn inputs(device: DeviceStatus) -> TrayInputs {
        TrayInputs {
            device,
            ..TrayInputs::default()
        }
    }

    #[test]
    fn waiting_at_start() {
        let view = tray_view(&TrayInputs::default());
        assert_eq!(view.icon, TrayIconKind::Waiting);
        assert_eq!(view.status_line, "No phone connected");
        assert_eq!(view.tooltip, "ShotHop: No phone connected");
        assert_eq!(view.pause_label, "Pause copying");
        assert_eq!(view.mode_label, "Switch to Wi-Fi");
        assert_eq!(view.switch_to, ConnectionMode::Wifi);
    }

    #[test]
    fn connected_shows_the_phone() {
        let view = tray_view(&inputs(connected()));
        assert_eq!(view.icon, TrayIconKind::Connected);
        assert_eq!(view.status_line, "Connected to SM S918B");
    }

    #[test]
    fn paused_beats_connected_and_error_beats_paused() {
        let mut i = inputs(connected());
        i.paused = true;
        let view = tray_view(&i);
        assert_eq!(view.icon, TrayIconKind::Paused);
        assert_eq!(view.pause_label, "Resume copying");
        assert_eq!(view.tooltip, "ShotHop: Connected to SM S918B (paused)");

        i.pipeline_error = true;
        let view = tray_view(&i);
        assert_eq!(view.icon, TrayIconKind::Error);
        assert!(view.tooltip.ends_with("(a screenshot couldn't be copied)"));

        let adb_down = inputs(DeviceStatus::from_error(&crate::adb::AdbError::Timeout(
            std::time::Duration::from_secs(15),
        )));
        let view = tray_view(&adb_down);
        assert_eq!(view.icon, TrayIconKind::Error);
        assert_eq!(view.tooltip, "ShotHop: adb isn't responding");
    }

    #[test]
    fn other_states_wait() {
        let mut status = connected();
        status.state = ConnectionState::NeedsAuthorization;
        assert_eq!(
            tray_view(&inputs(status.clone())).icon,
            TrayIconKind::Waiting
        );
        assert_eq!(
            tray_view(&inputs(status.clone())).status_line,
            "Tap Allow on your phone"
        );
        status.state = ConnectionState::Reconnecting;
        assert_eq!(tray_view(&inputs(status)).status_line, "Reconnecting...");
    }

    #[test]
    fn mode_switch_label_follows_the_mode() {
        let i = TrayInputs {
            mode: ConnectionMode::Wifi,
            ..TrayInputs::default()
        };
        let view = tray_view(&i);
        assert_eq!(view.mode_label, "Switch to USB");
        assert_eq!(view.switch_to, ConnectionMode::Usb);
    }

    #[test]
    fn the_update_item_says_when_one_is_waiting() {
        assert_eq!(
            tray_view(&TrayInputs::default()).update_label,
            "Check for updates"
        );
        let i = TrayInputs {
            update: Some("1.2.0".into()),
            ..TrayInputs::default()
        };
        assert_eq!(tray_view(&i).update_label, "Update available (1.2.0)");
    }

    #[test]
    fn long_names_fit_the_tooltip() {
        let mut status = connected();
        if let Some(active) = status.active.as_mut() {
            active.model = Some("X".repeat(300));
        }
        let view = tray_view(&inputs(status));
        assert!(view.tooltip.chars().count() <= 127);
        assert!(view.tooltip.ends_with("..."));
    }

    #[test]
    fn each_state_has_its_own_icon() {
        let kinds = [
            TrayIconKind::Connected,
            TrayIconKind::Waiting,
            TrayIconKind::Paused,
            TrayIconKind::Error,
        ];
        let icons: Vec<RgbaImage> = kinds.iter().map(|k| render_icon(*k).unwrap()).collect();
        for icon in &icons {
            assert_eq!(icon.dimensions(), (32, 32));
        }
        for (i, a) in icons.iter().enumerate() {
            for b in &icons[i + 1..] {
                assert_ne!(a.as_raw(), b.as_raw());
            }
        }
        // The dot's centre has the state's colour.
        let centre = |img: &RgbaImage| img.get_pixel(25, 25).0;
        assert_eq!(centre(&icons[0])[..3], GREEN);
        assert_eq!(centre(&icons[2])[..3], AMBER);
        assert_eq!(centre(&icons[3])[..3], RED);
        // Waiting is grey.
        assert!(
            icons[1]
                .pixels()
                .all(|p| p.0[0] == p.0[1] && p.0[1] == p.0[2])
        );
    }
}
