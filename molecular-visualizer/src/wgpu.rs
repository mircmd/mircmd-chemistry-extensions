// Copyright (c) 2026 Valery Vishnevskiy and Yury Vishnevskiy
// Licensed under the Apache 2.0 License

//! The part of wgpu's API the visualizer uses, over `wasi:webgpu`.
//!
//! The visualizer was written for the wgpu crate (in a browser, through WebGPU). In Mir Commander it
//! is a WebAssembly component whose GPU is the host's `wasi:webgpu`, and wgpu has no backend for it.
//! This module keeps wgpu's names and shapes (descriptors, enums, flags, methods) and translates each
//! call to the WIT interface, so the rendering code stays as it was. Only what the visualizer needs is
//! here; reading a buffer back is `Buffer::read`, an async function, instead of `map_async` with a
//! callback.

#![allow(dead_code)]

use std::borrow::Cow;
use std::num::{NonZeroU32, NonZeroU64};
use std::ops::{Bound, Range, RangeBounds};
use std::rc::Rc;

use crate::mircmd::gpu::canvas;
use crate::wasi::webgpu::webgpu as w;

pub type BufferAddress = u64;
pub type BufferSize = NonZeroU64;
pub type Label<'a> = Option<&'a str>;
pub const COPY_BUFFER_ALIGNMENT: BufferAddress = 4;

fn label(label: Label) -> Option<String> {
    label.map(str::to_owned)
}

// --- flags: the same bits as wgpu and WebGPU ------------------------------------------------------------

macro_rules! flags {
    ($name:ident { $($flag:ident = $bit:expr),* $(,)? } $(, $alias:ident = $value:expr)*) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        pub struct $name(u32);

        impl $name {
            $(pub const $flag: Self = Self($bit);)*
            $(pub const $alias: Self = Self($value);)*

            pub const fn empty() -> Self {
                Self(0)
            }

            pub const fn bits(self) -> u32 {
                self.0
            }

            pub const fn union(self, other: Self) -> Self {
                Self(self.0 | other.0)
            }

            pub const fn contains(self, other: Self) -> bool {
                self.0 & other.0 == other.0
            }
        }

        impl std::ops::BitOr for $name {
            type Output = Self;
            fn bitor(self, other: Self) -> Self {
                Self(self.0 | other.0)
            }
        }

        impl std::ops::BitOrAssign for $name {
            fn bitor_assign(&mut self, other: Self) {
                self.0 |= other.0;
            }
        }
    };
}

flags!(BufferUsages {
    MAP_READ = 1, MAP_WRITE = 2, COPY_SRC = 4, COPY_DST = 8, INDEX = 16, VERTEX = 32, UNIFORM = 64,
    STORAGE = 128, INDIRECT = 256, QUERY_RESOLVE = 512,
});
flags!(TextureUsages { COPY_SRC = 1, COPY_DST = 2, TEXTURE_BINDING = 4, STORAGE_BINDING = 8, RENDER_ATTACHMENT = 16 });
flags!(ShaderStages { VERTEX = 1, FRAGMENT = 2, COMPUTE = 4 }, NONE = 0, VERTEX_FRAGMENT = 3);
flags!(ColorWrites { RED = 1, GREEN = 2, BLUE = 4, ALPHA = 8 }, COLOR = 7, ALL = 15);

impl BufferUsages {
    fn wasi(self) -> w::GpuBufferUsage {
        w::GpuBufferUsage::from_bits_retain(self.0 as u16)
    }
}

impl TextureUsages {
    fn wasi(self) -> w::GpuTextureUsage {
        w::GpuTextureUsage::from_bits_retain(self.0 as u8)
    }
}

impl ShaderStages {
    fn wasi(self) -> w::GpuShaderStage {
        w::GpuShaderStage::from_bits_retain(self.0 as u8)
    }
}

impl ColorWrites {
    fn wasi(self) -> w::GpuColorWrite {
        w::GpuColorWrite::from_bits_retain(self.0 as u8)
    }
}

// --- enums ----------------------------------------------------------------------------------------------

macro_rules! enum_map {
    ($name:ident => $wasi:ident { $($variant:ident => $target:ident),* $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name {
            $($variant),*
        }

        impl $name {
            fn wasi(self) -> w::$wasi {
                match self {
                    $($name::$variant => w::$wasi::$target),*
                }
            }
        }
    };
}

enum_map!(TextureFormat => GpuTextureFormat {
    R8Unorm => R8unorm,
    Rgba8Unorm => Rgba8unorm,
    Rgba8UnormSrgb => Rgba8unormSrgb,
    Bgra8Unorm => Bgra8unorm,
    Bgra8UnormSrgb => Bgra8unormSrgb,
    Rgba16Float => Rgba16float,
    Depth32Float => Depth32float,
});

impl TextureFormat {
    pub fn is_srgb(self) -> bool {
        matches!(self, TextureFormat::Rgba8UnormSrgb | TextureFormat::Bgra8UnormSrgb)
    }

    fn from_wasi(format: w::GpuTextureFormat) -> Option<Self> {
        Some(match format {
            w::GpuTextureFormat::Bgra8unorm => TextureFormat::Bgra8Unorm,
            w::GpuTextureFormat::Rgba8unorm => TextureFormat::Rgba8Unorm,
            w::GpuTextureFormat::Bgra8unormSrgb => TextureFormat::Bgra8UnormSrgb,
            w::GpuTextureFormat::Rgba8unormSrgb => TextureFormat::Rgba8UnormSrgb,
            _ => return None,
        })
    }
}

enum_map!(VertexFormat => GpuVertexFormat {
    Float32 => Float32, Float32x2 => Float32x2, Float32x3 => Float32x3, Float32x4 => Float32x4,
    Uint32 => Uint32, Uint32x2 => Uint32x2, Uint32x3 => Uint32x3, Uint32x4 => Uint32x4,
});
enum_map!(VertexStepMode => GpuVertexStepMode { Vertex => Vertex, Instance => Instance });
enum_map!(IndexFormat => GpuIndexFormat { Uint16 => Uint16, Uint32 => Uint32 });
enum_map!(BlendFactor => GpuBlendFactor {
    Zero => Zero, One => One, Src => Src, OneMinusSrc => OneMinusSrc, SrcAlpha => SrcAlpha,
    OneMinusSrcAlpha => OneMinusSrcAlpha, Dst => Dst, OneMinusDst => OneMinusDst, DstAlpha => DstAlpha,
    OneMinusDstAlpha => OneMinusDstAlpha,
});
enum_map!(BlendOperation => GpuBlendOperation { Add => Add, Subtract => Subtract, ReverseSubtract => ReverseSubtract, Min => Min, Max => Max });
enum_map!(CompareFunction => GpuCompareFunction {
    Never => Never, Less => Less, Equal => Equal, LessEqual => LessEqual, Greater => Greater,
    NotEqual => NotEqual, GreaterEqual => GreaterEqual, Always => Always,
});
enum_map!(PrimitiveTopology => GpuPrimitiveTopology {
    PointList => PointList, LineList => LineList, LineStrip => LineStrip, TriangleList => TriangleList,
    TriangleStrip => TriangleStrip,
});
enum_map!(FrontFace => GpuFrontFace { Ccw => Ccw, Cw => Cw });
enum_map!(Face => GpuCullMode { Front => Front, Back => Back });
enum_map!(TextureDimension => GpuTextureDimension { D1 => D1, D2 => D2, D3 => D3 });
enum_map!(TextureViewDimension => GpuTextureViewDimension { D1 => D1, D2 => D2, D2Array => D2Array, Cube => Cube, D3 => D3 });
enum_map!(TextureAspect => GpuTextureAspect { All => All, StencilOnly => StencilOnly, DepthOnly => DepthOnly });
enum_map!(AddressMode => GpuAddressMode { ClampToEdge => ClampToEdge, Repeat => Repeat, MirrorRepeat => MirrorRepeat });
enum_map!(FilterMode => GpuFilterMode { Nearest => Nearest, Linear => Linear });
enum_map!(MipmapFilterMode => GpuMipmapFilterMode { Nearest => Nearest, Linear => Linear });
enum_map!(SamplerBindingType => GpuSamplerBindingType { Filtering => Filtering, NonFiltering => NonFiltering, Comparison => Comparison });
enum_map!(BufferBindingType => GpuBufferBindingType { Uniform => Uniform });
enum_map!(StoreOp => GpuStoreOp { Store => Store, Discard => Discard });

impl Default for PrimitiveTopology {
    fn default() -> Self {
        PrimitiveTopology::TriangleList
    }
}

impl Default for FrontFace {
    fn default() -> Self {
        FrontFace::Ccw
    }
}

impl Default for AddressMode {
    fn default() -> Self {
        AddressMode::ClampToEdge
    }
}

impl Default for FilterMode {
    fn default() -> Self {
        FilterMode::Nearest
    }
}

impl Default for MipmapFilterMode {
    fn default() -> Self {
        MipmapFilterMode::Nearest
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PolygonMode {
    #[default]
    Fill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureSampleType {
    Float { filterable: bool },
    Depth,
    Sint,
    Uint,
}

impl TextureSampleType {
    fn wasi(self) -> w::GpuTextureSampleType {
        match self {
            TextureSampleType::Float { filterable: true } => w::GpuTextureSampleType::Float,
            TextureSampleType::Float { filterable: false } => w::GpuTextureSampleType::UnfilterableFloat,
            TextureSampleType::Depth => w::GpuTextureSampleType::Depth,
            TextureSampleType::Sint => w::GpuTextureSampleType::Sint,
            TextureSampleType::Uint => w::GpuTextureSampleType::Uint,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl Color {
    pub const TRANSPARENT: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
    pub const BLACK: Self = Self {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    pub const WHITE: Self = Self {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };

    fn wasi(self) -> w::GpuColor {
        w::GpuColor {
            r: self.r,
            g: self.g,
            b: self.b,
            a: self.a,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LoadOp<V> {
    Clear(V),
    Load,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Operations<V> {
    pub load: LoadOp<V>,
    pub store: StoreOp,
}

// --- geometry of copies ---------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Extent3d {
    pub width: u32,
    pub height: u32,
    pub depth_or_array_layers: u32,
}

impl Extent3d {
    fn wasi(self) -> w::GpuExtent3D {
        w::GpuExtent3D {
            width: self.width,
            height: Some(self.height),
            depth_or_array_layers: Some(self.depth_or_array_layers),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Origin3d {
    pub x: u32,
    pub y: u32,
    pub z: u32,
}

impl Origin3d {
    pub const ZERO: Self = Self { x: 0, y: 0, z: 0 };

    fn wasi(self) -> w::GpuOrigin3D {
        w::GpuOrigin3D {
            x: Some(self.x),
            y: Some(self.y),
            z: Some(self.z),
        }
    }
}

pub struct TexelCopyTextureInfo<'a> {
    pub texture: &'a Texture,
    pub mip_level: u32,
    pub origin: Origin3d,
    pub aspect: TextureAspect,
}

impl TexelCopyTextureInfo<'_> {
    fn wasi(&self) -> w::GpuTexelCopyTextureInfo<'_> {
        w::GpuTexelCopyTextureInfo {
            texture: &self.texture.inner,
            mip_level: Some(self.mip_level),
            origin: Some(self.origin.wasi()),
            aspect: Some(self.aspect.wasi()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TexelCopyBufferLayout {
    pub offset: BufferAddress,
    pub bytes_per_row: Option<u32>,
    pub rows_per_image: Option<u32>,
}

impl TexelCopyBufferLayout {
    fn wasi(self) -> w::GpuTexelCopyBufferLayout {
        w::GpuTexelCopyBufferLayout {
            offset: Some(self.offset),
            bytes_per_row: self.bytes_per_row,
            rows_per_image: self.rows_per_image,
        }
    }
}

pub struct TexelCopyBufferInfo<'a> {
    pub buffer: &'a Buffer,
    pub layout: TexelCopyBufferLayout,
}

// --- device, queue, surface -----------------------------------------------------------------------------

/// The GPU of the program, from `wasi:webgpu`.
#[derive(Clone)]
pub struct Device {
    inner: Rc<w::GpuDevice>,
}

pub struct Queue {
    inner: w::GpuQueue,
}

/// Opens the GPU (the host's adapter and device).
pub async fn request_device() -> Result<(Device, Queue), String> {
    let gpu = w::get_gpu();
    let adapter = gpu.request_adapter(None).await.ok_or("no GPU adapter")?;
    let device = adapter.request_device(None).await.map_err(|_| "no GPU device")?;
    let queue = Queue { inner: device.queue() };
    Ok((Device { inner: Rc::new(device) }, queue))
}

/// The format the host's canvas prefers.
pub fn preferred_surface_format() -> TextureFormat {
    TextureFormat::from_wasi(w::get_gpu().get_preferred_canvas_format()).unwrap_or(TextureFormat::Bgra8Unorm)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentMode {
    Fifo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompositeAlphaMode {
    Opaque,
}

#[derive(Clone, Debug)]
pub struct SurfaceConfiguration {
    pub usage: TextureUsages,
    pub format: TextureFormat,
    pub width: u32,
    pub height: u32,
    pub present_mode: PresentMode,
    pub alpha_mode: CompositeAlphaMode,
    pub view_formats: Vec<TextureFormat>,
    pub desired_maximum_frame_latency: u32,
}

/// The host's canvas: the swapchain of the window's native view.
pub struct Surface;

pub struct SurfaceTexture {
    pub texture: Texture,
}

impl SurfaceTexture {
    pub fn present(self) {
        canvas::present();
    }
}

#[derive(Debug)]
pub struct SurfaceError;

impl Surface {
    pub fn configure(&self, device: &Device, config: &SurfaceConfiguration) {
        canvas::configure(&device.inner, config.width, config.height);
    }

    pub fn get_current_texture(&self) -> Result<SurfaceTexture, SurfaceError> {
        Ok(SurfaceTexture {
            texture: Texture {
                inner: Rc::new(canvas::current_texture()),
            },
        })
    }
}

pub struct SubmissionIndex;

impl Queue {
    pub fn write_buffer(&self, buffer: &Buffer, offset: BufferAddress, data: &[u8]) {
        let _ = self
            .inner
            .write_buffer_with_copy(&buffer.inner, offset, data, None, None);
    }

    pub fn write_texture(
        &self,
        texture: TexelCopyTextureInfo,
        data: &[u8],
        layout: TexelCopyBufferLayout,
        size: Extent3d,
    ) {
        self.inner
            .write_texture_with_copy(&texture.wasi(), data, layout.wasi(), size.wasi());
    }

    pub fn submit<I: IntoIterator<Item = CommandBuffer>>(&self, command_buffers: I) -> SubmissionIndex {
        let buffers: Vec<CommandBuffer> = command_buffers.into_iter().collect();
        let borrowed: Vec<&w::GpuCommandBuffer> = buffers.iter().map(|b| &b.inner).collect();
        self.inner.submit(&borrowed);
        SubmissionIndex
    }
}

// --- resources ------------------------------------------------------------------------------------------

pub struct Buffer {
    inner: w::GpuBuffer,
    size: BufferAddress,
}

pub struct BufferDescriptor<'a> {
    pub label: Label<'a>,
    pub size: BufferAddress,
    pub usage: BufferUsages,
    pub mapped_at_creation: bool,
}

#[derive(Clone, Copy)]
pub struct BufferSlice<'a> {
    buffer: &'a Buffer,
    offset: BufferAddress,
    size: BufferAddress,
}

#[derive(Clone, Copy)]
pub struct BufferBinding<'a> {
    pub buffer: &'a Buffer,
    pub offset: BufferAddress,
    pub size: Option<BufferSize>,
}

fn bounds(range: impl RangeBounds<BufferAddress>, size: BufferAddress) -> (BufferAddress, BufferAddress) {
    let start = match range.start_bound() {
        Bound::Included(&s) => s,
        Bound::Excluded(&s) => s + 1,
        Bound::Unbounded => 0,
    };
    let end = match range.end_bound() {
        Bound::Included(&e) => e + 1,
        Bound::Excluded(&e) => e,
        Bound::Unbounded => size,
    };
    (start, end.saturating_sub(start))
}

impl Buffer {
    pub fn slice(&self, range: impl RangeBounds<BufferAddress>) -> BufferSlice<'_> {
        let (offset, size) = bounds(range, self.size);
        BufferSlice {
            buffer: self,
            offset,
            size,
        }
    }

    pub fn as_entire_binding(&self) -> BindingResource<'_> {
        BindingResource::Buffer(BufferBinding {
            buffer: self,
            offset: 0,
            size: None,
        })
    }

    pub fn size(&self) -> BufferAddress {
        self.size
    }

    pub fn unmap(&self) {
        let _ = self.inner.unmap();
    }

    /// Reads a range of a MAP_READ buffer: maps it, copies the bytes, unmaps it. Replaces wgpu's
    /// `slice(..).map_async(..)` + `poll` + `get_mapped_range()`.
    pub async fn read(&self, range: Range<BufferAddress>) -> Result<Vec<u8>, String> {
        let size = range.end - range.start;
        self.inner
            .map_async(w::GpuMapMode::READ, Some(range.start), Some(size))
            .await
            .map_err(|e| format!("map_async: {e:?}"))?;
        let data = self
            .inner
            .get_mapped_range_get_with_copy(Some(range.start), Some(size))
            .map_err(|e| format!("{e:?}"));
        let _ = self.inner.unmap();
        data
    }
}

pub struct Texture {
    inner: Rc<w::GpuTexture>,
}

pub struct TextureDescriptor<'a> {
    pub label: Label<'a>,
    pub size: Extent3d,
    pub mip_level_count: u32,
    pub sample_count: u32,
    pub dimension: TextureDimension,
    pub format: TextureFormat,
    pub usage: TextureUsages,
    pub view_formats: &'a [TextureFormat],
}

#[derive(Clone, Default)]
pub struct TextureViewDescriptor<'a> {
    pub label: Label<'a>,
    pub format: Option<TextureFormat>,
    pub dimension: Option<TextureViewDimension>,
    pub aspect: Option<TextureAspect>,
}

pub struct TextureView {
    inner: w::GpuTextureView,
}

impl Texture {
    pub fn create_view(&self, descriptor: &TextureViewDescriptor) -> TextureView {
        let descriptor = w::GpuTextureViewDescriptor {
            format: descriptor.format.map(TextureFormat::wasi),
            dimension: descriptor.dimension.map(TextureViewDimension::wasi),
            usage: None,
            aspect: descriptor.aspect.map(TextureAspect::wasi),
            base_mip_level: None,
            mip_level_count: None,
            base_array_layer: None,
            array_layer_count: None,
            swizzle: None,
            label: label(descriptor.label),
        };
        TextureView {
            inner: self.inner.create_view(Some(&descriptor)),
        }
    }
}

#[derive(Clone, Default)]
pub struct SamplerDescriptor<'a> {
    pub label: Label<'a>,
    pub address_mode_u: AddressMode,
    pub address_mode_v: AddressMode,
    pub address_mode_w: AddressMode,
    pub mag_filter: FilterMode,
    pub min_filter: FilterMode,
    pub mipmap_filter: MipmapFilterMode,
    pub lod_min_clamp: f32,
    pub lod_max_clamp: f32,
    pub compare: Option<CompareFunction>,
    pub anisotropy_clamp: u16,
}

pub struct Sampler {
    inner: w::GpuSampler,
}

pub enum ShaderSource<'a> {
    Wgsl(Cow<'a, str>),
}

pub struct ShaderModuleDescriptor<'a> {
    pub label: Label<'a>,
    pub source: ShaderSource<'a>,
}

pub struct ShaderModule {
    inner: w::GpuShaderModule,
}

// --- binding --------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub enum BindingType {
    Buffer {
        ty: BufferBindingType,
        has_dynamic_offset: bool,
        min_binding_size: Option<BufferSize>,
    },
    Sampler(SamplerBindingType),
    Texture {
        sample_type: TextureSampleType,
        view_dimension: TextureViewDimension,
        multisampled: bool,
    },
}

#[derive(Clone, Copy)]
pub struct BindGroupLayoutEntry {
    pub binding: u32,
    pub visibility: ShaderStages,
    pub ty: BindingType,
    pub count: Option<NonZeroU32>,
}

pub struct BindGroupLayoutDescriptor<'a> {
    pub label: Label<'a>,
    pub entries: &'a [BindGroupLayoutEntry],
}

pub struct BindGroupLayout {
    inner: w::GpuBindGroupLayout,
}

#[derive(Clone, Copy)]
pub enum BindingResource<'a> {
    Buffer(BufferBinding<'a>),
    Sampler(&'a Sampler),
    TextureView(&'a TextureView),
}

#[derive(Clone, Copy)]
pub struct BindGroupEntry<'a> {
    pub binding: u32,
    pub resource: BindingResource<'a>,
}

pub struct BindGroupDescriptor<'a> {
    pub label: Label<'a>,
    pub layout: &'a BindGroupLayout,
    pub entries: &'a [BindGroupEntry<'a>],
}

pub struct BindGroup {
    inner: w::GpuBindGroup,
}

pub struct PipelineLayoutDescriptor<'a> {
    pub label: Label<'a>,
    pub bind_group_layouts: &'a [&'a BindGroupLayout],
    pub immediate_size: u32,
}

pub struct PipelineLayout {
    inner: w::GpuPipelineLayout,
}

// --- pipelines ------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VertexAttribute {
    pub format: VertexFormat,
    pub offset: BufferAddress,
    pub shader_location: u32,
}

#[derive(Clone, Debug)]
pub struct VertexBufferLayout<'a> {
    pub array_stride: BufferAddress,
    pub step_mode: VertexStepMode,
    pub attributes: &'a [VertexAttribute],
}

#[derive(Clone, Default)]
pub struct PipelineCompilationOptions<'a> {
    pub constants: &'a [(&'a str, f64)],
    pub zero_initialize_workgroup_memory: bool,
}

pub struct VertexState<'a> {
    pub module: &'a ShaderModule,
    pub entry_point: Option<&'a str>,
    pub compilation_options: PipelineCompilationOptions<'a>,
    pub buffers: &'a [VertexBufferLayout<'a>],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlendComponent {
    pub src_factor: BlendFactor,
    pub dst_factor: BlendFactor,
    pub operation: BlendOperation,
}

impl BlendComponent {
    pub const REPLACE: Self = Self {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::Zero,
        operation: BlendOperation::Add,
    };
    pub const OVER: Self = Self {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::OneMinusSrcAlpha,
        operation: BlendOperation::Add,
    };

    fn wasi(self) -> w::GpuBlendComponent {
        w::GpuBlendComponent {
            operation: Some(self.operation.wasi()),
            src_factor: Some(self.src_factor.wasi()),
            dst_factor: Some(self.dst_factor.wasi()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlendState {
    pub color: BlendComponent,
    pub alpha: BlendComponent,
}

impl BlendState {
    pub const REPLACE: Self = Self {
        color: BlendComponent::REPLACE,
        alpha: BlendComponent::REPLACE,
    };
    pub const ALPHA_BLENDING: Self = Self {
        color: BlendComponent {
            src_factor: BlendFactor::SrcAlpha,
            dst_factor: BlendFactor::OneMinusSrcAlpha,
            operation: BlendOperation::Add,
        },
        alpha: BlendComponent::OVER,
    };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorTargetState {
    pub format: TextureFormat,
    pub blend: Option<BlendState>,
    pub write_mask: ColorWrites,
}

pub struct FragmentState<'a> {
    pub module: &'a ShaderModule,
    pub entry_point: Option<&'a str>,
    pub compilation_options: PipelineCompilationOptions<'a>,
    pub targets: &'a [Option<ColorTargetState>],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PrimitiveState {
    pub topology: PrimitiveTopology,
    pub strip_index_format: Option<IndexFormat>,
    pub front_face: FrontFace,
    pub cull_mode: Option<Face>,
    pub unclipped_depth: bool,
    pub polygon_mode: PolygonMode,
    pub conservative: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StencilState {
    pub read_mask: u32,
    pub write_mask: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DepthBiasState {
    pub constant: i32,
    pub slope_scale: f32,
    pub clamp: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthStencilState {
    pub format: TextureFormat,
    pub depth_write_enabled: bool,
    pub depth_compare: CompareFunction,
    pub stencil: StencilState,
    pub bias: DepthBiasState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MultisampleState {
    pub count: u32,
    pub mask: u64,
    pub alpha_to_coverage_enabled: bool,
}

impl Default for MultisampleState {
    fn default() -> Self {
        Self {
            count: 1,
            mask: !0,
            alpha_to_coverage_enabled: false,
        }
    }
}

pub struct PipelineCache;

pub struct RenderPipelineDescriptor<'a> {
    pub label: Label<'a>,
    pub layout: Option<&'a PipelineLayout>,
    pub vertex: VertexState<'a>,
    pub primitive: PrimitiveState,
    pub depth_stencil: Option<DepthStencilState>,
    pub multisample: MultisampleState,
    pub fragment: Option<FragmentState<'a>>,
    pub multiview_mask: Option<NonZeroU32>,
    pub cache: Option<&'a PipelineCache>,
}

pub struct RenderPipeline {
    inner: w::GpuRenderPipeline,
}

// --- commands -------------------------------------------------------------------------------------------

pub struct CommandEncoderDescriptor<'a> {
    pub label: Label<'a>,
}

pub struct CommandEncoder {
    inner: w::GpuCommandEncoder,
}

pub struct CommandBuffer {
    inner: w::GpuCommandBuffer,
}

pub struct RenderPassColorAttachment<'a> {
    pub view: &'a TextureView,
    pub depth_slice: Option<u32>,
    pub resolve_target: Option<&'a TextureView>,
    pub ops: Operations<Color>,
}

pub struct RenderPassDepthStencilAttachment<'a> {
    pub view: &'a TextureView,
    pub depth_ops: Option<Operations<f32>>,
    pub stencil_ops: Option<Operations<u32>>,
}

pub struct QuerySet;
pub struct RenderPassTimestampWrites;

pub struct RenderPassDescriptor<'a> {
    pub label: Label<'a>,
    pub color_attachments: &'a [Option<RenderPassColorAttachment<'a>>],
    pub depth_stencil_attachment: Option<RenderPassDepthStencilAttachment<'a>>,
    pub timestamp_writes: Option<RenderPassTimestampWrites>,
    pub occlusion_query_set: Option<&'a QuerySet>,
    pub multiview_mask: Option<NonZeroU32>,
}

/// A render pass; it ends when dropped, as in wgpu.
pub struct RenderPass<'a> {
    inner: Option<w::GpuRenderPassEncoder>,
    _encoder: std::marker::PhantomData<&'a mut CommandEncoder>,
}

impl CommandEncoder {
    pub fn begin_render_pass<'a>(&'a mut self, descriptor: &RenderPassDescriptor<'_>) -> RenderPass<'a> {
        let color_attachments = descriptor
            .color_attachments
            .iter()
            .map(|attachment| {
                attachment.as_ref().map(|a| {
                    let (load_op, clear_value) = match a.ops.load {
                        LoadOp::Clear(color) => (w::GpuLoadOp::Clear, Some(color.wasi())),
                        LoadOp::Load => (w::GpuLoadOp::Load, None),
                    };
                    w::GpuRenderPassColorAttachment {
                        view: &a.view.inner,
                        depth_slice: a.depth_slice,
                        resolve_target: a.resolve_target.map(|t| &t.inner),
                        clear_value,
                        load_op,
                        store_op: a.ops.store.wasi(),
                    }
                })
            })
            .collect();
        let depth_stencil_attachment = descriptor.depth_stencil_attachment.as_ref().map(|d| {
            let (depth_load_op, depth_clear_value) = match d.depth_ops.map(|ops| ops.load) {
                Some(LoadOp::Clear(value)) => (Some(w::GpuLoadOp::Clear), Some(value)),
                Some(LoadOp::Load) => (Some(w::GpuLoadOp::Load), None),
                None => (None, None),
            };
            w::GpuRenderPassDepthStencilAttachment {
                view: &d.view.inner,
                depth_clear_value,
                depth_load_op,
                depth_store_op: d.depth_ops.map(|ops| ops.store.wasi()),
                depth_read_only: None,
                stencil_clear_value: None,
                stencil_load_op: None,
                stencil_store_op: None,
                stencil_read_only: None,
            }
        });
        let pass = self.inner.begin_render_pass(&w::GpuRenderPassDescriptor {
            color_attachments,
            depth_stencil_attachment,
            occlusion_query_set: None,
            timestamp_writes: None,
            max_draw_count: None,
            label: label(descriptor.label),
        });
        RenderPass {
            inner: Some(pass),
            _encoder: std::marker::PhantomData,
        }
    }

    pub fn copy_texture_to_buffer(
        &mut self,
        source: TexelCopyTextureInfo,
        destination: TexelCopyBufferInfo,
        size: Extent3d,
    ) {
        let destination = w::GpuTexelCopyBufferInfo {
            buffer: &destination.buffer.inner,
            offset: Some(destination.layout.offset),
            bytes_per_row: destination.layout.bytes_per_row,
            rows_per_image: destination.layout.rows_per_image,
        };
        self.inner
            .copy_texture_to_buffer(&source.wasi(), &destination, size.wasi());
    }

    pub fn finish(self) -> CommandBuffer {
        CommandBuffer {
            inner: self.inner.finish(None),
        }
    }
}

impl RenderPass<'_> {
    fn pass(&self) -> &w::GpuRenderPassEncoder {
        self.inner.as_ref().expect("the render pass has ended")
    }

    pub fn set_pipeline(&mut self, pipeline: &RenderPipeline) {
        self.pass().set_pipeline(&pipeline.inner);
    }

    pub fn set_bind_group<'b>(&mut self, index: u32, bind_group: impl Into<Option<&'b BindGroup>>, offsets: &[u32]) {
        let offsets = (!offsets.is_empty()).then(|| offsets.to_vec());
        let _ = self.pass().set_bind_group(
            index,
            bind_group.into().map(|g| &g.inner),
            offsets.as_deref(),
            None,
            None,
        );
    }

    pub fn set_vertex_buffer(&mut self, slot: u32, slice: BufferSlice) {
        self.pass()
            .set_vertex_buffer(slot, Some(&slice.buffer.inner), Some(slice.offset), Some(slice.size));
    }

    pub fn set_index_buffer(&mut self, slice: BufferSlice, format: IndexFormat) {
        self.pass()
            .set_index_buffer(&slice.buffer.inner, format.wasi(), Some(slice.offset), Some(slice.size));
    }

    pub fn set_viewport(&mut self, x: f32, y: f32, width: f32, height: f32, min_depth: f32, max_depth: f32) {
        self.pass().set_viewport(x, y, width, height, min_depth, max_depth);
    }

    pub fn draw(&mut self, vertices: Range<u32>, instances: Range<u32>) {
        self.pass().draw(
            vertices.end - vertices.start,
            Some(instances.end - instances.start),
            Some(vertices.start),
            Some(instances.start),
        );
    }

    pub fn draw_indexed(&mut self, indices: Range<u32>, base_vertex: i32, instances: Range<u32>) {
        self.pass().draw_indexed(
            indices.end - indices.start,
            Some(instances.end - instances.start),
            Some(indices.start),
            Some(base_vertex),
            Some(instances.start),
        );
    }
}

impl Drop for RenderPass<'_> {
    fn drop(&mut self) {
        if let Some(pass) = self.inner.take() {
            pass.end();
        }
    }
}

// --- the device's constructors --------------------------------------------------------------------------

impl Device {
    /// For the host's canvas, which takes the device itself.
    pub fn wasi(&self) -> &w::GpuDevice {
        &self.inner
    }

    pub fn create_buffer(&self, descriptor: &BufferDescriptor) -> Buffer {
        let inner = self.inner.create_buffer(&w::GpuBufferDescriptor {
            size: descriptor.size,
            usage: descriptor.usage.wasi(),
            mapped_at_creation: Some(descriptor.mapped_at_creation),
            label: label(descriptor.label),
        });
        Buffer {
            inner,
            size: descriptor.size,
        }
    }

    pub fn create_texture(&self, descriptor: &TextureDescriptor) -> Texture {
        let view_formats: Vec<w::GpuTextureFormat> = descriptor.view_formats.iter().map(|f| f.wasi()).collect();
        let inner = self.inner.create_texture(&w::GpuTextureDescriptor {
            size: descriptor.size.wasi(),
            mip_level_count: Some(descriptor.mip_level_count),
            sample_count: Some(descriptor.sample_count),
            dimension: Some(descriptor.dimension.wasi()),
            format: descriptor.format.wasi(),
            usage: descriptor.usage.wasi(),
            view_formats: (!view_formats.is_empty()).then_some(view_formats),
            texture_binding_view_dimension: None,
            label: label(descriptor.label),
        });
        Texture { inner: Rc::new(inner) }
    }

    pub fn create_sampler(&self, descriptor: &SamplerDescriptor) -> Sampler {
        let inner = self.inner.create_sampler(Some(&w::GpuSamplerDescriptor {
            address_mode_u: Some(descriptor.address_mode_u.wasi()),
            address_mode_v: Some(descriptor.address_mode_v.wasi()),
            address_mode_w: Some(descriptor.address_mode_w.wasi()),
            mag_filter: Some(descriptor.mag_filter.wasi()),
            min_filter: Some(descriptor.min_filter.wasi()),
            mipmap_filter: Some(descriptor.mipmap_filter.wasi()),
            lod_min_clamp: None,
            lod_max_clamp: None,
            compare: descriptor.compare.map(CompareFunction::wasi),
            max_anisotropy: None,
            label: label(descriptor.label),
        }));
        Sampler { inner }
    }

    pub fn create_shader_module(&self, descriptor: ShaderModuleDescriptor) -> ShaderModule {
        let ShaderSource::Wgsl(code) = descriptor.source;
        let inner = self.inner.create_shader_module(&w::GpuShaderModuleDescriptor {
            code: code.into_owned(),
            compilation_hints: None,
            label: label(descriptor.label),
        });
        ShaderModule { inner }
    }

    pub fn create_bind_group_layout(&self, descriptor: &BindGroupLayoutDescriptor) -> BindGroupLayout {
        let entries = descriptor
            .entries
            .iter()
            .map(|entry| {
                let mut wasi = w::GpuBindGroupLayoutEntry {
                    binding: entry.binding,
                    visibility: entry.visibility.wasi(),
                    buffer: None,
                    sampler: None,
                    texture: None,
                    storage_texture: None,
                };
                match entry.ty {
                    BindingType::Buffer {
                        ty,
                        has_dynamic_offset,
                        min_binding_size,
                    } => {
                        wasi.buffer = Some(w::GpuBufferBindingLayout {
                            type_: Some(ty.wasi()),
                            has_dynamic_offset: Some(has_dynamic_offset),
                            min_binding_size: min_binding_size.map(NonZeroU64::get),
                        })
                    }
                    BindingType::Sampler(ty) => {
                        wasi.sampler = Some(w::GpuSamplerBindingLayout { type_: Some(ty.wasi()) })
                    }
                    BindingType::Texture {
                        sample_type,
                        view_dimension,
                        multisampled,
                    } => {
                        wasi.texture = Some(w::GpuTextureBindingLayout {
                            sample_type: Some(sample_type.wasi()),
                            view_dimension: Some(view_dimension.wasi()),
                            multisampled: Some(multisampled),
                        })
                    }
                }
                wasi
            })
            .collect();
        let inner = self.inner.create_bind_group_layout(&w::GpuBindGroupLayoutDescriptor {
            entries,
            label: label(descriptor.label),
        });
        BindGroupLayout { inner }
    }

    pub fn create_bind_group(&self, descriptor: &BindGroupDescriptor) -> BindGroup {
        let entries = descriptor
            .entries
            .iter()
            .map(|entry| w::GpuBindGroupEntry {
                binding: entry.binding,
                resource: match entry.resource {
                    BindingResource::Buffer(binding) => w::GpuBindingResource::GpuBufferBinding(w::GpuBufferBinding {
                        buffer: &binding.buffer.inner,
                        offset: Some(binding.offset),
                        size: binding.size.map(NonZeroU64::get),
                    }),
                    BindingResource::Sampler(sampler) => w::GpuBindingResource::GpuSampler(&sampler.inner),
                    BindingResource::TextureView(view) => w::GpuBindingResource::GpuTextureView(&view.inner),
                },
            })
            .collect();
        let inner = self.inner.create_bind_group(&w::GpuBindGroupDescriptor {
            layout: &descriptor.layout.inner,
            entries,
            label: label(descriptor.label),
        });
        BindGroup { inner }
    }

    pub fn create_pipeline_layout(&self, descriptor: &PipelineLayoutDescriptor) -> PipelineLayout {
        let layouts: Vec<Option<&w::GpuBindGroupLayout>> =
            descriptor.bind_group_layouts.iter().map(|l| Some(&l.inner)).collect();
        let inner = self.inner.create_pipeline_layout(&w::GpuPipelineLayoutDescriptor {
            bind_group_layouts: layouts,
            immediate_size: Some(descriptor.immediate_size),
            label: label(descriptor.label),
        });
        PipelineLayout { inner }
    }

    pub fn create_render_pipeline(&self, descriptor: &RenderPipelineDescriptor) -> RenderPipeline {
        let vertex_attributes: Vec<Vec<w::GpuVertexAttribute>> = descriptor
            .vertex
            .buffers
            .iter()
            .map(|layout| {
                layout
                    .attributes
                    .iter()
                    .map(|a| w::GpuVertexAttribute {
                        format: a.format.wasi(),
                        offset: a.offset,
                        shader_location: a.shader_location,
                    })
                    .collect()
            })
            .collect();
        let buffers = descriptor
            .vertex
            .buffers
            .iter()
            .zip(vertex_attributes)
            .map(|(layout, attributes)| {
                Some(w::GpuVertexBufferLayout {
                    array_stride: layout.array_stride,
                    step_mode: Some(layout.step_mode.wasi()),
                    attributes,
                })
            })
            .collect();
        let fragment = descriptor.fragment.as_ref().map(|f| w::GpuFragmentState {
            module: &f.module.inner,
            entry_point: f.entry_point.map(str::to_owned),
            constants: None,
            targets: f
                .targets
                .iter()
                .map(|t| {
                    t.map(|t| w::GpuColorTargetState {
                        format: t.format.wasi(),
                        blend: t.blend.map(|b| w::GpuBlendState {
                            color: b.color.wasi(),
                            alpha: b.alpha.wasi(),
                        }),
                        write_mask: Some(t.write_mask.wasi()),
                    })
                })
                .collect(),
        });
        let p = &descriptor.primitive;
        let primitive = w::GpuPrimitiveState {
            topology: Some(p.topology.wasi()),
            strip_index_format: p.strip_index_format.map(IndexFormat::wasi),
            front_face: Some(p.front_face.wasi()),
            cull_mode: Some(match p.cull_mode {
                Some(face) => face.wasi(),
                None => w::GpuCullMode::None,
            }),
            unclipped_depth: Some(p.unclipped_depth),
        };
        let depth_stencil = descriptor.depth_stencil.map(|d| w::GpuDepthStencilState {
            format: d.format.wasi(),
            depth_write_enabled: Some(d.depth_write_enabled),
            depth_compare: Some(d.depth_compare.wasi()),
            stencil_front: None,
            stencil_back: None,
            stencil_read_mask: None,
            stencil_write_mask: None,
            depth_bias: Some(d.bias.constant),
            depth_bias_slope_scale: Some(d.bias.slope_scale),
            depth_bias_clamp: Some(d.bias.clamp),
        });
        let m = descriptor.multisample;
        let inner = self.inner.create_render_pipeline(w::GpuRenderPipelineDescriptor {
            vertex: w::GpuVertexState {
                module: &descriptor.vertex.module.inner,
                entry_point: descriptor.vertex.entry_point.map(str::to_owned),
                constants: None,
                buffers: Some(buffers),
            },
            primitive: Some(primitive),
            depth_stencil,
            multisample: Some(w::GpuMultisampleState {
                count: Some(m.count),
                mask: Some(m.mask as u32),
                alpha_to_coverage_enabled: Some(m.alpha_to_coverage_enabled),
            }),
            fragment,
            layout: match descriptor.layout {
                Some(layout) => w::GpuLayoutMode::Specific(&layout.inner),
                None => w::GpuLayoutMode::Auto,
            },
            label: label(descriptor.label),
        });
        RenderPipeline { inner }
    }

    pub fn create_command_encoder(&self, descriptor: &CommandEncoderDescriptor) -> CommandEncoder {
        let inner = self.inner.create_command_encoder(Some(&w::GpuCommandEncoderDescriptor {
            label: label(descriptor.label),
        }));
        CommandEncoder { inner }
    }
}

pub mod util {
    //! wgpu::util: a buffer created with its contents.

    use super::{Buffer, BufferAddress, BufferDescriptor, BufferUsages, Device, Label};

    pub struct BufferInitDescriptor<'a> {
        pub label: Label<'a>,
        pub contents: &'a [u8],
        pub usage: BufferUsages,
    }

    pub trait DeviceExt {
        fn create_buffer_init(&self, descriptor: &BufferInitDescriptor) -> Buffer;
    }

    impl DeviceExt for Device {
        fn create_buffer_init(&self, descriptor: &BufferInitDescriptor) -> Buffer {
            // WebGPU needs sizes in multiples of 4; an empty buffer still gets 4 bytes
            let size = (descriptor.contents.len() as BufferAddress).div_ceil(4).max(1) * 4;
            let buffer = self.create_buffer(&BufferDescriptor {
                label: descriptor.label,
                size,
                usage: descriptor.usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            if !descriptor.contents.is_empty() {
                let mut contents = descriptor.contents.to_vec();
                contents.resize(size as usize, 0);
                let _ = self
                    .inner
                    .queue()
                    .write_buffer_with_copy(&buffer.inner, 0, &contents, None, None);
            }
            buffer
        }
    }
}
