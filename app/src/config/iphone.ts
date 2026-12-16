// The iPhone shortcut's iCloud install link. Intentionally empty (docs/DECISIONS.md): everyone
// builds the shortcut once from the setup guide, so QR 1 on the iPhone setup panel is a QR code
// of the guide (iphoneSetupUrl). If a link is ever set here, for example
// "https://www.icloud.com/shortcuts/0123456789abcdef0123456789abcdef", QR 1 installs the
// shortcut from it and the guide stays one small link away.
export const iphoneShortcutUrl = "";

// The interactive iPhone setup guide on the website. With iphoneShortcutUrl empty (the normal
// case) the panel shows it as a QR code (to open on the iPhone) and its button opens it on the PC;
// once the link is set, the panel adds a small "Setup guide" link to it. The Rust core opens
// the same address (`IPHONE_GUIDE_URL` in src-tauri/src/commands.rs; a test keeps them equal).
export const iphoneSetupUrl = "https://shothop.lakshitha.me/iphone-setup";
