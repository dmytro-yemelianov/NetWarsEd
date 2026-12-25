use netwars_client::spatial::ViewRays;
use netwars_modern::{batch::Vertex, properties, sky::Sky, view::ViewRect};
use std::sync::Arc;
use winit::{dpi::PhysicalSize, window::Window};

pub struct Gpu {
    instance: wgpu::Instance,
    window: Arc<Window>,
    adapter: wgpu::Adapter,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    sky: Sky,
    sky_view: Option<ViewRays>,
    view_scale: wgpu::Buffer,
    bindings: wgpu::BindGroup,
    wide: bool,
    vertices: wgpu::Buffer,
    capacity: u64,
    samples: u32,
    multisample: Option<wgpu::TextureView>,
}

impl Gpu {
    pub async fn new(
        window: Arc<Window>,
        size: PhysicalSize<u32>,
        smooth: bool,
    ) -> Result<Self, String> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| e.to_string())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("NetWars modern device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
            })
            .await
            .map_err(|e| e.to_string())?;
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("GPU surface has no supported configuration")?;
        let supported_formats = surface.get_capabilities(&adapter).formats;
        if let Some(format) = [
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureFormat::Rgba8Unorm,
        ]
        .into_iter()
        .find(|format| supported_formats.contains(format))
        {
            config.format = format;
        }
        surface.configure(&device, &config);
        let samples = if smooth
            && adapter
                .get_texture_format_features(config.format)
                .flags
                .sample_count_supported(properties::MSAA_SAMPLES)
        {
            properties::MSAA_SAMPLES
        } else {
            1
        };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("NetWars batch shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("NetWars ordered batch"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4],
                }],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState {
                count: samples,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let sky = Sky::new(&device, &queue, config.format, samples);
        let view_scale = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("NetWars view scale"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("NetWars batch bindings"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: view_scale.as_entire_binding(),
            }],
        });
        let capacity = properties::INITIAL_VERTEX_BUFFER_BYTES;
        let vertices = Self::buffer(&device, capacity);
        let multisample =
            Self::multisample_view(&device, config.format, config.width, config.height, samples);
        Ok(Self {
            instance,
            window,
            adapter,
            surface,
            device,
            queue,
            config,
            pipeline,
            sky,
            sky_view: None,
            view_scale,
            bindings,
            wide: false,
            vertices,
            capacity,
            samples,
            multisample,
        })
    }

    fn multisample_view(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        samples: u32,
    ) -> Option<wgpu::TextureView> {
        (samples > 1).then(|| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("NetWars multisample target"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        })
    }

    fn buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("NetWars reusable vertices"),
            size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    pub fn size(&self) -> PhysicalSize<u32> {
        PhysicalSize::new(self.config.width, self.config.height)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.multisample = Self::multisample_view(
            &self.device,
            self.config.format,
            width,
            height,
            self.samples,
        );
    }

    pub fn recover_surface(&mut self) -> Result<(), String> {
        let surface = self
            .instance
            .create_surface(self.window.clone())
            .map_err(|e| e.to_string())?;
        let capabilities = surface.get_capabilities(&self.adapter);
        if !capabilities.formats.contains(&self.config.format)
            || !capabilities
                .present_modes
                .contains(&self.config.present_mode)
            || (self.config.alpha_mode != wgpu::CompositeAlphaMode::Auto
                && !capabilities.alpha_modes.contains(&self.config.alpha_mode))
        {
            return Err(
                "recreated GPU surface no longer supports the active format or presentation mode"
                    .into(),
            );
        }
        surface.configure(&self.device, &self.config);
        self.surface = surface;
        Ok(())
    }

    /// Area of the target that shows the game.
    fn frame_rect(&self, width: u32, height: u32) -> ViewRect {
        if self.wide {
            ViewRect::frame(width as f32, height as f32)
        } else {
            ViewRect::fit(width as f32, height as f32)
        }
    }

    fn encode_frame(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        multisample: Option<&wgpu::TextureView>,
        (width, height): (u32, u32),
        count: usize,
    ) {
        let view = ViewRect::fit(width as f32, height as f32);
        let scale = [view.width / width as f32, view.height / height as f32];
        self.queue.write_buffer(
            &self.view_scale,
            0,
            bytemuck::cast_slice(&[scale[0], scale[1], 0.0, 0.0]),
        );
        // The sky covers the whole target, so its edges are that much further out.
        let sky = self.sky_view.map(|rays| ViewRays {
            center: rays.center,
            right_edge: rays.right_edge.map(|v| v / scale[0]),
            bottom_edge: rays.bottom_edge.map(|v| v / scale[1]),
        });
        self.sky.set_view(&self.queue, sky);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("NetWars ordered primitives"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: multisample.unwrap_or(target),
                resolve_target: multisample.map(|_| target),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let rect = self.frame_rect(width, height);
        // Fractional viewport edges may cover a pixel whose center is just
        // outside the logical content. Keep every such pixel in the bars.
        const ROUNDING: f32 = 0.01;
        let left = (rect.x - ROUNDING).ceil().max(0.0) as u32;
        let top = (rect.y - ROUNDING).ceil().max(0.0) as u32;
        let right = ((rect.x + rect.width + ROUNDING).floor() as u32).min(width);
        let bottom = ((rect.y + rect.height + ROUNDING).floor() as u32).min(height);
        if right > left && bottom > top {
            pass.set_scissor_rect(left, top, right - left, bottom - top);
            self.sky.draw(&mut pass);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bindings, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.draw(0..count as u32, 0..1);
        }
    }

    pub fn render(
        &mut self,
        vertices: &[Vertex],
        sky: Option<ViewRays>,
        wide: bool,
    ) -> Result<(), wgpu::SurfaceError> {
        self.sky_view = sky;
        self.wide = wide;
        let bytes = bytemuck::cast_slice(vertices);
        if bytes.len() as u64 > self.capacity {
            self.capacity = (bytes.len() as u64).next_power_of_two();
            self.vertices = Self::buffer(&self.device, self.capacity);
        }
        if !bytes.is_empty() {
            self.queue.write_buffer(&self.vertices, 0, bytes);
        }
        let frame = self.surface.get_current_texture()?;
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("NetWars frame"),
            });
        self.encode_frame(
            &mut encoder,
            &view,
            self.multisample.clone().as_ref(),
            (self.config.width, self.config.height),
            vertices.len(),
        );
        self.queue.submit(Some(encoder.finish()));
        frame.present();
        Ok(())
    }

    /// Read back a frame using the same view and pipeline as the window.
    pub fn capture(
        &mut self,
        count: usize,
        path: &std::path::Path,
        width: u32,
        height: u32,
    ) -> Result<(), String> {
        let extent = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("NetWars smoke frame"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let multisample = Self::multisample_view(
            &self.device,
            self.config.format,
            width,
            height,
            self.samples,
        );
        let row_bytes = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("NetWars smoke readback"),
            size: u64::from(row_bytes * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("NetWars smoke capture"),
            });
        self.encode_frame(
            &mut encoder,
            &view,
            multisample.as_ref(),
            (width, height),
            count,
        );
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row_bytes),
                    rows_per_image: Some(height),
                },
            },
            extent,
        );
        self.queue.submit(Some(encoder.finish()));
        let slice = readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        self.device
            .poll(wgpu::PollType::Wait)
            .map_err(|error| error.to_string())?;
        rx.recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;
        let bytes = slice.get_mapped_range();
        let bgra = match self.config.format {
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => true,
            wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb => false,
            other => return Err(format!("unsupported capture format {other:?}")),
        };
        let mut ppm = format!("P6\n{width} {height}\n255\n").into_bytes();
        let mut visible = 0usize;
        let rect = self.frame_rect(width, height);
        let mut outside = 0usize;
        for (y, row) in bytes.chunks_exact(row_bytes as usize).enumerate() {
            for (x, pixel) in row[..width as usize * 4].chunks_exact(4).enumerate() {
                if pixel[0] != 0 || pixel[1] != 0 || pixel[2] != 0 {
                    visible += 1;
                    if !rect.contains((x as f32 + 0.5, y as f32 + 0.5)) {
                        outside += 1;
                    }
                }
                if bgra {
                    ppm.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
                } else {
                    ppm.extend_from_slice(&pixel[..3]);
                }
            }
        }
        drop(bytes);
        readback.unmap();
        if visible < 100 {
            return Err(format!("GPU capture has only {visible} non-black pixels"));
        }
        if outside != 0 {
            return Err(format!(
                "GPU capture drew {outside} pixels outside the aspect-preserving viewport"
            ));
        }
        std::fs::write(path, ppm).map_err(|error| error.to_string())
    }
}
