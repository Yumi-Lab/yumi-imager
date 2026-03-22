#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_catalog,
            commands::get_os_for_board,
            commands::image_from_path,
            commands::list_disks,
            commands::start_flash,
            commands::cancel_flash,
            commands::cancel_flash_device,
            commands::check_full_disk_access,
            commands::open_fda_settings,
            commands::download_image,
            commands::extract_image,
            commands::verify_image,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Yumi Imager");
}
