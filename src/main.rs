#[allow(
    unused,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    unused_doc_comments
)]
pub mod shaders {
    include!(concat!(env!("OUT_DIR"), "/shaders.rs"));
}

pub mod app;
{% if compute %}pub mod compute;{% endif %}
pub mod gpu;
pub mod hot_reload;
pub mod renderer;

use winit::event_loop::{ControlFlow, EventLoop};

fn main() -> color_eyre::Result<()> {
    {% if web %}
    #[cfg(target_arch = "wasm32")]
    {
        console_error_panic_hook::set_once();
        tracing_wasm::set_as_global_default();
    }
    #[cfg(not(target_arch = "wasm32"))]
    tracing_subscriber::fmt::init();
    {% else %}
    tracing_subscriber::fmt::init();
    {% endif %}

    color_eyre::install()?;

    let mut app = app::App::new();

    let event_loop = EventLoop::new()?;
    {% if web %}
    #[cfg(target_arch = "wasm32")]
    event_loop.set_control_flow(ControlFlow::Wait);
    #[cfg(not(target_arch = "wasm32"))]
    event_loop.set_control_flow(ControlFlow::Poll);
    {% else %}
    event_loop.set_control_flow(ControlFlow::Poll);
    {% endif %}
    event_loop.run_app(&mut app)?;

    Ok(())
}
