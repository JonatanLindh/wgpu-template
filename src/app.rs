use std::sync::Arc;

use web_time::Instant;
use winit::{
    application::ApplicationHandler, event::WindowEvent, event_loop::ActiveEventLoop,
    window::Window,
};

use glam::Vec2;

use crate::{
    gpu::GpuState,
    hot_reload::ShaderWatcher,
    renderer::Renderer,
    shaders::ShaderEntry,
};
{% if compute %}use crate::compute::Compute;{% endif %}

struct ActiveState {
    gpu: GpuState,
    egui_state: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
    renderer: Renderer,
    {% if compute %}compute: Compute,{% endif %}
    watcher: ShaderWatcher,
}

impl ActiveState {
    async fn new(window: Arc<Window>, egui_ctx: &egui::Context) -> Self {
        let gpu = GpuState::new(window).await;

        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui::viewport::ViewportId::ROOT,
            &gpu.window,
            Some(gpu.window.scale_factor() as f32),
            None,
            None,
        );

        let egui_renderer =
            egui_wgpu::Renderer::new(&gpu.ctx.device, gpu.ctx.surface_format, Default::default());

        {% if compute %}let compute = Compute::new(&gpu.ctx);{% endif %}
        let renderer = Renderer::new(&gpu.ctx, {% if compute %}compute.data_buffer(){% endif %});
        let watcher = ShaderWatcher::new();

        Self {
            gpu,
            egui_state,
            egui_renderer,
            renderer,
            {% if compute %}compute,{% endif %}
            watcher,
        }
    }

    fn try_reload_shaders(&mut self) {
        use crate::hot_reload::reload_shader_module;

        if let Some(module) = reload_shader_module(&self.gpu.ctx, ShaderEntry::Shader) {
            self.renderer.rebuild_pipeline(&self.gpu.ctx, &module);
        }
        {% if compute %}
        if let Some(module) = reload_shader_module(&self.gpu.ctx, ShaderEntry::Compute) {
            self.compute.rebuild_pipeline(&self.gpu.ctx, &module);
        }
        {% endif %}
    }

    fn run_ui(&mut self, egui_ctx: &egui::Context, fps: f32) -> (egui::FullOutput, Vec2) {
        let raw_input = self.egui_state.take_egui_input(&self.gpu.window);

        let mut mouse = Vec2::ZERO;

        let full_output = egui_ctx.run_ui(raw_input, |ui| {
            egui::Panel::right("controls")
                .min_size(200.0)
                .max_size(320.0)
                .show_inside(ui, |ui| {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("{{project-name}}")
                            .size(16.0)
                            .strong()
                            .color(egui::Color32::from_gray(220)),
                    );
                    ui.add_space(4.0);
                    ui.label(format!("{fps:.0} fps"));
                });

            if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                mouse = Vec2::new(pos.x, pos.y);
            }
        });

        (full_output, mouse)
    }

    fn encode_egui(
        &mut self,
        egui_ctx: &egui::Context,
        full_output: egui::FullOutput,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
    ) {
        self.egui_state
            .handle_platform_output(&self.gpu.window, full_output.platform_output);

        let paint_jobs = egui_ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [
                self.gpu.surface_config.width,
                self.gpu.surface_config.height,
            ],
            pixels_per_point: self.gpu.window.scale_factor() as f32,
        };

        for (id, image_delta) in &full_output.textures_delta.set {
            self.egui_renderer.update_texture(
                &self.gpu.ctx.device,
                &self.gpu.ctx.queue,
                *id,
                image_delta,
            );
        }

        self.egui_renderer.update_buffers(
            &self.gpu.ctx.device,
            &self.gpu.ctx.queue,
            encoder,
            &paint_jobs,
            &screen_descriptor,
        );

        {
            let render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Egui Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            self.egui_renderer.render(
                &mut render_pass.forget_lifetime(),
                &paint_jobs,
                &screen_descriptor,
            );
        }

        for id in &full_output.textures_delta.free {
            self.egui_renderer.free_texture(id);
        }
    }
}

fn spawn_gpu_init(
    tx: flume::Sender<ActiveState>,
    window: Arc<Window>,
    egui_ctx: egui::Context,
) {
    let win = Arc::clone(&window);
    let future = async move {
        let state = ActiveState::new(win, &egui_ctx).await;
        let _ = tx.send_async(state).await;
        window.request_redraw();
    };

    {% if web %}
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(future);
    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(|| pollster::block_on(future));
    {% else %}
    std::thread::spawn(|| pollster::block_on(future));
    {% endif %}
}

pub struct App {
    egui_ctx: egui::Context,
    state: Option<ActiveState>,
    tx: flume::Sender<ActiveState>,
    rx: flume::Receiver<ActiveState>,
    start_time: Instant,
    last_frame: Instant,
    fps: f32,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        let egui_ctx = egui::Context::default();
        egui_ctx.set_visuals(egui::Visuals::dark());
        let now = Instant::now();
        let (tx, rx) = flume::bounded(1);
        Self {
            egui_ctx,
            state: None,
            tx,
            rx,
            start_time: now,
            last_frame: now,
            fps: 0.0,
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.state.is_none() {
            let window = Arc::new(
                event_loop
                    .create_window(Window::default_attributes().with_title("{{project-name}}"))
                    .unwrap(),
            );

            {% if web %}
            #[cfg(target_arch = "wasm32")]
            {
                use winit::platform::web::WindowExtWebSys;
                let canvas = window.canvas().expect("should have a canvas");
                web_sys::window()
                    .unwrap()
                    .document()
                    .unwrap()
                    .body()
                    .unwrap()
                    .append_child(&canvas)
                    .unwrap();
            }
            {% endif %}

            spawn_gpu_init(self.tx.clone(), window, self.egui_ctx.clone());
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        // Pick up newly initialized state from the async init channel
        if self.state.is_none() {
            if let Ok(state) = self.rx.try_recv() {
                self.state = Some(state);
            }
        }

        let Some(state) = &mut self.state else { return };

        if state.gpu.window.id() != window_id {
            return;
        }

        let _ = state.egui_state.on_window_event(&state.gpu.window, &event);

        match event {
            WindowEvent::CloseRequested
            | WindowEvent::KeyboardInput {
                event:
                    winit::event::KeyEvent {
                        physical_key:
                            winit::keyboard::PhysicalKey::Code(winit::keyboard::KeyCode::Escape),
                        state: winit::event::ElementState::Pressed,
                        ..
                    },
                ..
            } => {
                self.state = None;
                event_loop.exit();
            }

            WindowEvent::Resized(size) => {
                state.gpu.resize(size);
                state.gpu.window.request_redraw();
            }

            WindowEvent::RedrawRequested => {
                // Hot-reload shaders in debug builds
                if state.watcher.poll() {
                    state.try_reload_shaders();
                }

                let output = match state.gpu.surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(t) => t,
                    wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                        state.gpu.reconfigure_surface();
                        t
                    }
                    wgpu::CurrentSurfaceTexture::Outdated => {
                        state.gpu.reconfigure_surface();
                        return;
                    }
                    wgpu::CurrentSurfaceTexture::Lost => {
                        if state
                            .gpu
                            .device_lost
                            .load(std::sync::atomic::Ordering::Relaxed)
                        {
                            let window = Arc::clone(&state.gpu.window);
                            self.state = None;
                            spawn_gpu_init(
                                self.tx.clone(),
                                window,
                                self.egui_ctx.clone(),
                            );
                        } else {
                            state.gpu.recreate_surface();
                        }
                        return;
                    }
                    wgpu::CurrentSurfaceTexture::Timeout => {
                        tracing::warn!("Surface texture timeout");
                        return;
                    }
                    _ => {
                        tracing::warn!("Dropped frame");
                        return;
                    }
                };

                let view = output
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());

                let mut encoder =
                    state
                        .gpu
                        .ctx
                        .device
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("Frame Encoder"),
                        });

                // Track frame time
                let now = Instant::now();
                let dt = (now - self.last_frame).as_secs_f32();
                self.last_frame = now;
                // Smoothed FPS (exponential moving average)
                self.fps = self.fps * 0.95 + (1.0 / dt) * 0.05;

                // Run egui
                let (full_output, mouse) = state.run_ui(&self.egui_ctx, self.fps);

                // Update uniforms
                let w = state.gpu.surface_config.width;
                let h = state.gpu.surface_config.height;
                let time = self.start_time.elapsed().as_secs_f32();
                state.renderer.prepare(&state.gpu.ctx, time, mouse, w, h);

                // Compute pass
                {% if compute %}state.compute.dispatch(&state.gpu.ctx, &mut encoder, time);{% endif %}

                // Scene pass
                {
                    let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("Scene Pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                            depth_slice: None,
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    state.renderer.render(&mut rpass);
                }

                // Egui overlay
                state.encode_egui(&self.egui_ctx, full_output, &mut encoder, &view);

                state.gpu.ctx.queue.submit(Some(encoder.finish()));
                output.present();
                state.gpu.window.request_redraw();
            }

            _ => {}
        }
    }
}
