//! The real Windows clipboard held open by another app. Its own test binary,
//! so it never races `clipboard.rs` (Cargo runs test binaries one at a
//! time). The clipboard is held only for the moment the test needs, and is
//! let go as soon as the test ends, even if it fails (the helper's input
//! closes).

#[cfg(windows)]
#[test]
fn a_clipboard_held_by_another_app_gives_a_clear_message_then_works() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use shothop_lib::screenshot::{ClipboardSink, SystemClipboard};

    // Another app (PowerShell here) opens the clipboard and keeps it open
    // until it reads a line, as a clipboard manager or remote desktop might.
    // The clipboard must be opened for a window: opened for no window
    // (`OpenClipboard(NULL)`), Windows doesn't stop other apps opening it.
    const HOLDER: &str = r#"
Add-Type -AssemblyName System.Windows.Forms
$owner = New-Object System.Windows.Forms.Form
$sig = '[DllImport("user32.dll")] public static extern bool OpenClipboard(System.IntPtr h);
[DllImport("user32.dll")] public static extern bool CloseClipboard();'
Add-Type -Namespace ShotHopTest -Name Clip -MemberDefinition $sig
$opened = $false
for ($i = 0; $i -lt 50 -and -not $opened; $i++) {
  $opened = [ShotHopTest.Clip]::OpenClipboard($owner.Handle)
  if (-not $opened) { Start-Sleep -Milliseconds 100 }
}
if (-not $opened) { [Console]::Out.WriteLine('busy'); exit 1 }
[Console]::Out.WriteLine('locked'); [Console]::Out.Flush()
$null = [Console]::In.ReadLine()
[ShotHopTest.Clip]::CloseClipboard() | Out-Null
[Console]::Out.WriteLine('released'); [Console]::Out.Flush()
"#;

    let previous_text = arboard::Clipboard::new()
        .and_then(|mut c| c.get_text())
        .ok();
    let mut holder = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", HOLDER])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(holder.stdout.take().unwrap()).lines();
    assert_eq!(lines.next().unwrap().unwrap(), "locked");

    let image = image::RgbaImage::from_pixel(4, 3, image::Rgba([1, 2, 3, 255]));
    let started = Instant::now();
    let err = SystemClipboard.set_image(&image).unwrap_err();
    let waited = started.elapsed();

    // Let go of the clipboard before checking anything else.
    let mut input = holder.stdin.take().unwrap();
    writeln!(input).unwrap();
    drop(input);
    assert_eq!(lines.next().unwrap().unwrap(), "released");
    holder.wait().unwrap();

    assert_eq!(
        err,
        "the clipboard is in use by another app. ShotHop will try again."
    );
    // Short tries only: the pipeline retries on the next tick.
    assert!(waited < Duration::from_secs(5), "waited {waited:?}");

    // Once it's free, copying works.
    SystemClipboard.set_image(&image).unwrap();
    let back = arboard::Clipboard::new().unwrap().get_image().unwrap();
    assert_eq!((back.width, back.height), (4, 3));

    if let Some(text) = previous_text {
        let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(text));
    }
}
