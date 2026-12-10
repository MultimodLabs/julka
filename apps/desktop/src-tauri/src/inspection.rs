#[cfg(not(debug_assertions))]
compile_error!("the mcp-bridge feature is for development builds only");

use tauri::ipc::CapabilityBuilder;
use tauri::{App, Builder, Manager, Runtime};

const LOCAL_ONLY: &str = "127.0.0.1";

pub fn with_bridge<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder.plugin(
        tauri_plugin_mcp_bridge::Builder::new()
            .bind_address(LOCAL_ONLY)
            .build(),
    )
}

pub fn allow_bridge<R: Runtime>(app: &App<R>) -> tauri::Result<()> {
    app.add_capability(
        CapabilityBuilder::new("mcp-bridge")
            .window("main")
            .permission("mcp-bridge:default"),
    )
}
