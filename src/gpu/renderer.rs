use std::borrow::Cow;

use web_sys::HtmlCanvasElement;

use super::Uniforms;

const MAX_CANVAS_SIZE: u32 = 4096;

/// A shader compilation or pipeline validation failure.
#[derive(Debug, Clone)]
pub struct ShaderError {
    pub summary: String,
    pub details: Vec<String>,
}

impl ShaderError {
    fn new(summary: impl Into<String>, details: Vec<String>) -> Self {
        Self {
            summary: summary.into(),
            details,
        }
    }
}

/// Owns the WebGPU device, surface and the currently active pipeline.
pub struct Renderer {
    // Keep the instance alive for as long as the surface/device exist.
    _instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    canvas: HtmlCanvasElement,
    uniform_buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    pipeline_layout: wgpu::PipelineLayout,
    pipeline: Option<wgpu::RenderPipeline>,
    dimension: [u32; 2],
    adapter_name: String,
}

impl Renderer {
    /// Initializes WebGPU for the canvas.
    ///
    /// Returns a human-readable error when WebGPU is unavailable or the
    /// adapter/device cannot be created. The caller is responsible for showing
    /// that message instead of crashing.
    pub async fn new(canvas: HtmlCanvasElement) -> Result<Self, String> {
        ensure_webgpu_available()?;

        let [width, height] = physical_size(&canvas);
        canvas.set_width(width);
        canvas.set_height(height);

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::BROWSER_WEBGPU,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });

        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|error| format!("Unable to create the WebGPU canvas surface: {error}"))?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(|error| {
                format!(
                    "No compatible WebGPU adapter was found. \
                     Make sure hardware acceleration is enabled in your browser. ({error})"
                )
            })?;

        let adapter_info = adapter.get_info();
        let adapter_name = if adapter_info.name.trim().is_empty() {
            "WebGPU".to_string()
        } else {
            adapter_info.name
        };

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Shader Playground device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                ..Default::default()
            })
            .await
            .map_err(|error| format!("Unable to create the WebGPU device: {error}"))?;

        let capabilities = surface.get_capabilities(&adapter);
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .or_else(|| capabilities.formats.first().copied())
            .ok_or_else(|| "The canvas does not expose any surface format.".to_string())?;

        let mut config = surface
            .get_default_config(&adapter, width, height)
            .ok_or_else(|| "The canvas is not compatible with this WebGPU adapter.".to_string())?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::Fifo;
        config.width = width;
        config.height = height;
        surface.configure(&device, &config);

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Shader Playground uniforms"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: core::num::NonZeroU64::new(
                        std::mem::size_of::<Uniforms>() as u64,
                    ),
                },
                count: None,
            }],
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Shader Playground uniform buffer"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Shader Playground bind group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Shader Playground pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        Ok(Self {
            _instance: instance,
            surface,
            device,
            queue,
            config,
            canvas,
            uniform_buffer,
            bind_group,
            pipeline_layout,
            pipeline: None,
            dimension: [width, height],
            adapter_name,
        })
    }

    /// Compiles WGSL and (on success) replaces the active pipeline.
    ///
    /// Returns warnings on success. On failure the previously working pipeline
    /// stays intact so the preview keeps showing the last good frame.
    pub async fn compile(&mut self, source: &str) -> Result<Vec<String>, ShaderError> {
        let module = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Shader Playground user shader"),
                source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(source)),
            });

        let info = module.get_compilation_info().await;
        let mut errors = Vec::new();
        let mut warnings = Vec::new();

        for message in info.messages {
            let location = message
                .location
                .map(|location| {
                    format!(
                        "line {}, column {}",
                        location.line_number, location.line_position
                    )
                })
                .unwrap_or_else(|| "shader".to_string());

            let text = format!("{location}: {}", message.message);
            match message.message_type {
                wgpu::CompilationMessageType::Error => errors.push(text),
                wgpu::CompilationMessageType::Warning => warnings.push(text),
                wgpu::CompilationMessageType::Info => {}
            }
        }

        if !errors.is_empty() {
            return Err(ShaderError::new("WGSL compilation failed", errors));
        }

        // Compilation info catches WGSL front-end errors; pipeline creation
        // additionally validates entry points, bindings and render state.
        let error_scope = self
            .device
            .push_error_scope(wgpu::ErrorFilter::Validation);

        let pipeline = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Shader Playground pipeline"),
                layout: Some(&self.pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.config.format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });

        if let Some(error) = error_scope.pop().await {
            return Err(ShaderError::new(
                "Shader pipeline validation failed",
                vec![error.to_string()],
            ));
        }

        self.pipeline = Some(pipeline);
        Ok(warnings)
    }

    /// Draws one frame. `time` is in seconds and `mouse` is in UV space.
    pub fn render(&mut self, time: f32, mouse: [f32; 2]) -> Result<(), String> {
        let [width, height] = physical_size(&self.canvas);
        if width != self.dimension[0] || height != self.dimension[1] {
            self.dimension = [width, height];
            self.canvas.set_width(width);
            self.canvas.set_height(height);
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }

        let uniforms = Uniforms::new(width, height, time, mouse);
        self.queue
            .write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(&uniforms));

        let texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => texture,
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => texture,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                // The canvas changed (tab moved to another screen, resize,
                // GPU reset). Refresh the configuration and retry next frame.
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded => return Ok(()),
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err("WebGPU surface validation failed while acquiring a frame.".to_string())
            }
        };

        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Shader Playground frame"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Shader Playground render pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.02,
                            g: 0.025,
                            b: 0.04,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            if let Some(pipeline) = &self.pipeline {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
        }

        self.queue.submit([encoder.finish()]);
        self.queue.present(texture);
        Ok(())
    }

    pub fn adapter_name(&self) -> &str {
        &self.adapter_name
    }

    pub fn size(&self) -> [u32; 2] {
        self.dimension
    }
}

/// Returns `true` only when `navigator.gpu` exists.
pub fn ensure_webgpu_available() -> Result<(), String> {
    let window = web_sys::window()
        .ok_or_else(|| "This application must run in a web browser.".to_string())?;
    let navigator = window.navigator();
    let gpu = js_sys::Reflect::get(navigator.as_ref(), &wasm_bindgen::JsValue::from_str("gpu"))
        .ok();

    match gpu {
        Some(value) if !value.is_undefined() && !value.is_null() => Ok(()),
        _ => Err(
            "WebGPU is not available in this browser. Use a recent version of Chrome, \
             Edge, Firefox or Safari with WebGPU enabled, and make sure hardware \
             acceleration is turned on."
                .to_string(),
        ),
    }
}

fn physical_size(canvas: &HtmlCanvasElement) -> [u32; 2] {
    let dpr = web_sys::window()
        .map(|window| window.device_pixel_ratio().clamp(1.0, 2.0))
        .unwrap_or(1.0);

    let width = (canvas.client_width() as f64 * dpr)
        .round()
        .clamp(1.0, MAX_CANVAS_SIZE as f64) as u32;
    let height = (canvas.client_height() as f64 * dpr)
        .round()
        .clamp(1.0, MAX_CANVAS_SIZE as f64) as u32;
    [width, height]
}
