mod api;
mod app_state;

use std::net::SocketAddr;
use std::path::PathBuf;

use dick_kernel::AppPaths;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop};
use tao::window::WindowBuilder;
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;
use wry::WebViewBuilder;

use crate::app_state::AppState;

fn resolve_dirs() -> (PathBuf, PathBuf) {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));

    // Prefer `./web`, fallback to sibling `../Direct-Interface-Cork-bore-Kit_/web` during migration
    let candidates = [
        PathBuf::from("web"),
        PathBuf::from("../Direct-Interface-Cork-bore-Kit_/web"),
        exe_dir.join("web"),
    ];
    let web_dir = candidates
        .into_iter()
        .find(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from("web"));

    let base_dir = std::env::current_dir().unwrap_or(exe_dir);
    (base_dir, web_dir)
}

fn main() {
    tracing_subscriber::fmt::init();

    let (base_dir, web_dir) = resolve_dirs();
    let paths = AppPaths::discover(&base_dir, &web_dir);
    let state = AppState::new(paths.clone());

    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let addr: SocketAddr = rt.block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind local port");
        let addr = listener.local_addr().expect("local addr");

        let app = api::router(state)
            .fallback_service(ServeDir::new(&paths.web_dir))
            .layer(CorsLayer::permissive());

        tokio::spawn(async move {
            axum::serve(listener, app).await.expect("axum serve");
        });
        addr
    });

    let url = format!("http://{addr}/index.html");
    let bridge_script = format!(
        r#"
        (function() {{
            if (window.pywebview && window.pywebview.api) return;
            const base = "http://{addr}/api/";
            const apiProxy = new Proxy({{}}, {{
                get(_, prop) {{
                    return async function(...args) {{
                        const resp = await fetch(base + String(prop), {{
                            method: "POST",
                            headers: {{ "Content-Type": "application/json" }},
                            body: JSON.stringify(args)
                        }});
                        return await resp.json();
                    }};
                }}
            }});
            window.pywebview = {{ api: apiProxy }};
            window.dispatchEvent(new Event("pywebviewready"));
        }})();
        "#
    );

    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("Direct-Interface Cork-bore Kit (Rust)")
        .with_inner_size(tao::dpi::LogicalSize::new(1280.0, 820.0))
        .build(&event_loop)
        .expect("build window");

    let _webview = WebViewBuilder::new()
        .with_url(&url)
        .with_initialization_script(&bridge_script)
        .build(&window)
        .expect("build webview");

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    });
}
