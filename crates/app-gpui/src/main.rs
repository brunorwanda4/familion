#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::{Arc, Mutex};

use gpui_kit::{AppContext, TitlebarOptions, WindowOptions, px, size};
use umuryango_app::RootView;
use umuryango_app::assets::AppAssets;
use umuryango_app::db_facade::LocalDatabase;
use umuryango_app::http_client::ReqwestHttpClient;
use umuryango_app::state::AppState;
use umuryango_app::theme::archivo_font_bytes;
use umuryango_app::window_state::{
    MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH, resolve_startup_window, save_window_state,
};

fn main() {
    println!("Initializing Familion GPUI desktop/mobile application...");
    let db = LocalDatabase::open_default().unwrap_or_else(|err| {
        eprintln!(
            "Warning: Failed to open local SQLite database ({}): {:?}",
            LocalDatabase::default_db_path().display(),
            err
        );
        LocalDatabase::open_in_memory().unwrap()
    });
    let state = AppState::default();
    let db_arc = Arc::new(Mutex::new(db));

    println!(
        "Application ready. API: {}, Locale: {:?}",
        state.api_base_url, state.locale
    );

    let app = gpui_kit::application()
        .with_assets(AppAssets)
        .with_http_client(Arc::new(ReqwestHttpClient::with_db(Arc::clone(&db_arc))));
    app.run(move |cx| {
        gpui_kit::init(cx);

        if let Err(e) = cx.text_system().add_fonts(archivo_font_bytes()) {
            eprintln!("Warning: Failed to load bundled Archivo fonts: {:?}", e);
        }

        let (initial_window_state, window_bounds) = resolve_startup_window(cx);
        let shared_window_state = Arc::new(Mutex::new(initial_window_state));

        let quit_window_state = Arc::clone(&shared_window_state);
        cx.on_app_quit(move |_| {
            if let Ok(locked) = quit_window_state.lock() {
                let _ = save_window_state(&locked);
            }
            async {}
        })
        .detach();

        let options = WindowOptions {
            window_bounds: Some(window_bounds),
            window_min_size: Some(size(px(MIN_WINDOW_WIDTH), px(MIN_WINDOW_HEIGHT))),
            titlebar: Some(TitlebarOptions {
                title: Some("Familion".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            ..Default::default()
        };

        let db_clone = Arc::clone(&db_arc);
        let window_state_clone = Arc::clone(&shared_window_state);
        let _ = gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                RootView::new_with_window_state(
                    state,
                    Some(db_clone),
                    Some(window_state_clone),
                    window,
                    cx,
                )
            })
        });
    });
}
