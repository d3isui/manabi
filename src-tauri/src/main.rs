// The desktop shell. It opens the window, finds the data folder and hands every
// request from the UI to manabi-core. All real logic lives in the core crate.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use manabi_core::{pack::load_packs, App, Store};
use serde_json::{json, Value};
use tauri::Manager;

/// Courses compiled into the app: the pack and, if it has one, its audio. Add new packs here.
const BUILTIN_PACKS: &[manabi_core::pack::Builtin] = &[
    (include_str!("../../packs/ja-n5.json"), Some(include_bytes!("../../packs/ja-n5.audio"))),
    (include_str!("../../packs/ja-n4.json"), Some(include_bytes!("../../packs/ja-n4.audio"))),
    (include_str!("../../packs/ja-n3.json"), Some(include_bytes!("../../packs/ja-n3.audio"))),
    (include_str!("../../packs/ja-n2.json"), Some(include_bytes!("../../packs/ja-n2.audio"))),
    (include_str!("../../packs/ja-n1.json"), Some(include_bytes!("../../packs/ja-n1.audio"))),
    (include_str!("../../packs/es-mx-a1.json"), Some(include_bytes!("../../packs/es-mx-a1.audio"))),
    (include_str!("../../packs/es-mx-a2.json"), Some(include_bytes!("../../packs/es-mx-a2.audio"))),
    (include_str!("../../packs/es-mx-b1.json"), Some(include_bytes!("../../packs/es-mx-b1.audio"))),
    (include_str!("../../packs/es-mx-b2.json"), Some(include_bytes!("../../packs/es-mx-b2.audio"))),
    (include_str!("../../packs/es-mx-c1.json"), Some(include_bytes!("../../packs/es-mx-c1.audio"))),
    (include_str!("../../packs/ko-topik1.json"), Some(include_bytes!("../../packs/ko-topik1.audio"))),
    (include_str!("../../packs/ko-topik2.json"), Some(include_bytes!("../../packs/ko-topik2.audio"))),
    (include_str!("../../packs/ko-topik3.json"), Some(include_bytes!("../../packs/ko-topik3.audio"))),
    (include_str!("../../packs/ko-topik4.json"), Some(include_bytes!("../../packs/ko-topik4.audio"))),
    (include_str!("../../packs/ko-topik5.json"), Some(include_bytes!("../../packs/ko-topik5.audio"))),
    (include_str!("../../packs/ko-topik6.json"), Some(include_bytes!("../../packs/ko-topik6.audio"))),
];

#[tauri::command]
fn call(app: tauri::State<'_, App>, cmd: String, args: Value) -> Result<Value, String> {
    app.dispatch(&cmd, &args).map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let data = app.path().app_data_dir()?;
            let pack_dir = data.join("packs");
            std::fs::create_dir_all(&pack_dir)?;
            let (packs, problems) = load_packs(BUILTIN_PACKS, Some(&pack_dir));
            for p in &problems {
                eprintln!("pack problem: {p}");
            }
            let db = data.join("progress.sqlite3");
            let store = Store::open(&db)?;
            app.manage(App::new(packs, store).with_info(json!({
                "version": app.package_info().version.to_string(),
                "database": db.display().to_string(),
                "pack_dir": pack_dir.display().to_string(),
                "pack_problems": problems,
            })));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("error while running Manabi");
}
