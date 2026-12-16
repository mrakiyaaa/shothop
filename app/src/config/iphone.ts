// The iPhone shortcut's iCloud install link (QR 1 on the iPhone setup panel).
//
// Build the shortcut once from docs/iphone-shortcut.md, share it with
// "Copy iCloud Link", and paste the link here, for example
// "https://www.icloud.com/shortcuts/0123456789abcdef0123456789abcdef".
// While it's empty, the panel says "Shortcut link not set yet" and shows a
// QR code of the setup guide (iphoneSetupUrl) instead.
export const iphoneShortcutUrl = "";

// The interactive iPhone setup guide on the website. While iphoneShortcutUrl is empty the
// panel shows it as a QR code (to open on the iPhone) and its button opens it on the PC;
// once the link is set, the panel adds a small "Setup guide" link to it. The Rust core opens
// the same address (`IPHONE_GUIDE_URL` in src-tauri/src/commands.rs; a test keeps them equal).
export const iphoneSetupUrl = "https://shothop.lakshitha.me/iphone-setup";
