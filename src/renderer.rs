use glam::Vec2;

use crate::{
    gpu::GpuContext,
    shaders::shader::{self, WgpuBindGroup0, WgpuBindGroup0Entries, WgpuBindGroup0EntriesParams},
};
{% if compute %}
use crate::shaders::shader::{WgpuBindGroup1, WgpuBindGroup1Entries, WgpuBindGroup1EntriesParams};
{% endif %}

pub struct Renderer {
    pipeline: wgpu::RenderPipeline,
    bind_group: WgpuBindGroup0,
    {% if compute %}wave_bind_group: WgpuBindGroup1,{% endif %}
    uniform_buf: wgpu::Buffer,
    frame: u32,
}

impl Renderer {
    pub fn new(ctx: &GpuContext, {% if compute %}wave_buf: &wgpu::Buffer{% endif %}) -> Self {
        let se = crate::shaders::ShaderEntry::Shader;
        let shader = se.create_shader_module_embed_source(&ctx.device);

        let pipeline = Self::create_pipeline(ctx, &shader);

        let uniform_buf = ctx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Uniforms"),
            size: size_of::<shader::Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group = WgpuBindGroup0::from_bindings(
            &ctx.device,
            WgpuBindGroup0Entries::new(WgpuBindGroup0EntriesParams {
                u: uniform_buf.as_entire_buffer_binding(),
            }),
        );

        {% if compute %}
        let wave_bind_group = WgpuBindGroup1::from_bindings(
            &ctx.device,
            WgpuBindGroup1Entries::new(WgpuBindGroup1EntriesParams {
                wave_data: wave_buf.as_entire_buffer_binding(),
            }),
        );
        {% endif %}

        Self {
            pipeline,
            bind_group,
            {% if compute %}wave_bind_group,{% endif %}
            uniform_buf,
            frame: 0,
        }
    }

    fn create_pipeline(ctx: &GpuContext, shader: &wgpu::ShaderModule) -> wgpu::RenderPipeline {
        let se = crate::shaders::ShaderEntry::Shader;
        let pipeline_layout = se.create_pipeline_layout(&ctx.device);

        ctx.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Render Pipeline"),
                layout: Some(&pipeline_layout),
                vertex: shader::vertex_state(shader, &shader::vs_main_entry()),
                fragment: Some(shader::fragment_state(
                    shader,
                    &shader::fs_main_entry([Some(wgpu::ColorTargetState {
                        format: ctx.surface_format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })]),
                )),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
    }

    pub fn rebuild_pipeline(&mut self, ctx: &GpuContext, shader: &wgpu::ShaderModule) {
        self.pipeline = Self::create_pipeline(ctx, shader);
    }

    pub fn prepare(
        &mut self,
        ctx: &GpuContext,
        time: f32,
        mouse: Vec2,
        width: u32,
        height: u32,
    ) {
        let uniforms = shader::Uniforms(
            Vec2::new(width as f32, height as f32),
            mouse,
            time,
            self.frame,
        );
        ctx.queue
            .write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));
        self.frame += 1;
    }

    pub fn render<'p>(&'p self, rpass: &mut wgpu::RenderPass<'p>) {
        rpass.set_pipeline(&self.pipeline);
        self.bind_group.set(rpass);
        {% if compute %}self.wave_bind_group.set(rpass);{% endif %}
        rpass.draw(0..3, 0..1);
    }
}
