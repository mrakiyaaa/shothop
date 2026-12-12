//! ShotHop core: copies new Android screenshots to the Windows clipboard.

pub mod adb;
mod commands;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![commands::adb_version])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("ShotHop could not start: {e}");
        std::process::exit(1);
    }
}
