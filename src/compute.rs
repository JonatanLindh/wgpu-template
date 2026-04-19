use crate::{
    gpu::GpuContext,
    shaders::compute::{self, WgpuBindGroup0, WgpuBindGroup0Entries, WgpuBindGroup0EntriesParams},
};

const ELEMENT_COUNT: u32 = 1024;

pub struct Compute {
    pipeline: wgpu::ComputePipeline,
    bind_group: WgpuBindGroup0,
    param_buf: wgpu::Buffer,
    data_buf: wgpu::Buffer,
}

impl Compute {
    pub fn new(ctx: &GpuContext) -> Self {
        let se = crate::shaders::ShaderEntry::Compute;
        let module = se.create_shader_module_embed_source(&ctx.device);

        let pipeline = Self::create_pipeline(ctx, &module);

        let param_buf = ctx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Compute Params"),
            size: size_of::<compute::Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let data_buf = ctx.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Compute Data"),
            size: (ELEMENT_COUNT as u64) * size_of::<f32>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });

        let bind_group = WgpuBindGroup0::from_bindings(
            &ctx.device,
            WgpuBindGroup0Entries::new(WgpuBindGroup0EntriesParams {
                params: param_buf.as_entire_buffer_binding(),
                data: data_buf.as_entire_buffer_binding(),
            }),
        );

        Self {
            pipeline,
            bind_group,
            param_buf,
            data_buf,
        }
    }

    fn create_pipeline(ctx: &GpuContext, module: &wgpu::ShaderModule) -> wgpu::ComputePipeline {
        let se = crate::shaders::ShaderEntry::Compute;
        let layout = se.create_pipeline_layout(&ctx.device);

        ctx.device
            .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Compute Pipeline"),
                layout: Some(&layout),
                module,
                entry_point: Some(compute::ENTRY_MAIN),
                compilation_options: Default::default(),
                cache: None,
            })
    }

    pub fn rebuild_pipeline(&mut self, ctx: &GpuContext, module: &wgpu::ShaderModule) {
        self.pipeline = Self::create_pipeline(ctx, module);
    }

    pub fn dispatch(&self, ctx: &GpuContext, encoder: &mut wgpu::CommandEncoder, time: f32) {
        let params = compute::Params(time, ELEMENT_COUNT);
        ctx.queue
            .write_buffer(&self.param_buf, 0, bytemuck::bytes_of(&params));

        let mut cpass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Compute Pass"),
            timestamp_writes: None,
        });
        cpass.set_pipeline(&self.pipeline);
        self.bind_group.set(&mut cpass);
        cpass.dispatch_workgroups(ELEMENT_COUNT.div_ceil(64), 1, 1);
    }

    pub fn data_buffer(&self) -> &wgpu::Buffer {
        &self.data_buf
    }
}
