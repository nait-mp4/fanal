//! Moteur de rendu wgpu : ombres en cascade, HDR, eau, volumes, flou lumineux, interface.
use crate::blocks::tx;
use crate::gen::CS;
use crate::mesh::{MeshOut, DV, FAR_N, FAR_TILE};
use crate::world::NS;
use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Mat4, Vec3, Vec4};
use rustc_hash::FxHashMap;
use std::collections::{BTreeMap, VecDeque};
use wgpu::util::DeviceExt;

pub const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const LDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SHADOW: u32 = 2048;
const MAX_SEC: usize = 16384;
const MSAA: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Globals {
    pub vp: Mat4,
    pub ivp: Mat4,
    pub cam_i: [i32; 4],
    pub cam_f: Vec4,
    pub sun: Vec4,
    pub sun_col: Vec4,
    pub zen: Vec4,
    pub hor: Vec4,
    pub glow: Vec4,
    pub amb: Vec4,
    pub fog: Vec4,
    pub casc: [Mat4; 3],
    pub casc_d: Vec4,
    pub lantern: Vec4,
    pub lantern_col: Vec4,
    pub misc: Vec4,
    pub ink: Vec4,
    pub moon: Vec4,
    pub sund: Vec4,
    pub extra: Vec4,
    pub lamps: [Vec4; 16],
    pub beacons: [Vec4; 4],
    pub wx: Vec4,
    pub betes: [Vec4; 2],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default, Debug)]
pub struct EV {
    pub p: [f32; 3],
    pub n: [i8; 4],
    pub uv: [f32; 2],
    pub col: [u8; 4],
    pub tex: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct EInst {
    pub m: [[f32; 4]; 3],
    pub light: [f32; 4],
    pub tint: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct UV {
    pub p: [f32; 2],
    pub uv: [f32; 2],
    pub c: [f32; 4],
}

pub struct Camera {
    pub pos: DVec3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}
impl Camera {
    pub fn dir(&self) -> Vec3 {
        Vec3::new(-self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), -self.yaw.cos() * self.pitch.cos())
    }
    pub fn view(&self) -> Mat4 {
        Mat4::from_rotation_z(self.roll) * Mat4::from_rotation_x(-self.pitch) * Mat4::from_rotation_y(-self.yaw)
    }
}
/// Ce que le jeu demande de dessiner pour une image.
pub struct Frame {
    /// neige tenant au sol, 0..1
    pub frost: f32,
    pub cam: Camera,
    pub time: f32,
    pub sky: Sky,
    pub lantern: Option<(Vec3, f32, Vec3)>,
    pub lamps: Vec<Vec4>,
    /// bêtes lumineuses
    pub betes: [Vec4; 2],
    pub underwater: bool,
    pub wx: Vec4,
    pub exposure: f32,
    pub ink: Vec4,
    pub hurt: f32,
    pub far_cut: f32,
    /// (modèle, instance) ; positions relatives à la caméra
    pub beacons: [Vec4; 4],
    pub ents: Vec<(usize, EInst)>,
    pub view_ents: Vec<(usize, EInst)>,
    pub parts: Vec<EV>,
    pub ui: Vec<UV>,
}
#[derive(Clone, Copy)]
pub struct Sky {
    pub sun: Vec3,
    pub light: Vec3,
    pub light_col: Vec3,
    pub zen: Vec3,
    pub hor: Vec3,
    pub glow: Vec3,
    pub amb: Vec3,
    pub night: f32,
    pub fog: f32,
    pub clouds: f32,
    pub moon_phase: f32,
    pub spin: f32,
}

/// Allocateur premier-ajusté avec fusion des trous.
struct Arena {
    buf: wgpu::Buffer,
    stride: u64,
    cap: u32,
    free: BTreeMap<u32, u32>,
}
impl Arena {
    fn new(d: &wgpu::Device, label: &str, stride: u64, cap: u32, usage: wgpu::BufferUsages) -> Arena {
        let buf = d.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: stride * cap as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        Arena { buf, stride, cap, free: BTreeMap::from([(0, cap)]) }
    }
    fn alloc<T: Pod>(&mut self, q: &wgpu::Queue, data: &[T]) -> Range {
        if data.is_empty() {
            return Range::default();
        }
        let n = (std::mem::size_of_val(data) as u64 / self.stride) as u32;
        let Some((&o, &len)) = self.free.iter().find(|(_, l)| **l >= n) else { return Range::default() };
        self.free.remove(&o);
        if len > n {
            self.free.insert(o + n, len - n);
        }
        q.write_buffer(&self.buf, o as u64 * self.stride, bytemuck::cast_slice(data));
        Range { o, n }
    }
    fn release(&mut self, r: Range) {
        if r.n == 0 {
            return;
        }
        let (mut o, mut n) = (r.o, r.n);
        if let Some((&po, &pn)) = self.free.range(..o).next_back() {
            if po + pn == o {
                self.free.remove(&po);
                o = po;
                n += pn;
            }
        }
        if let Some(nn) = self.free.remove(&(o + n)) {
            n += nn;
        }
        self.free.insert(o, n);
    }
}
#[derive(Clone, Copy, Default)]
struct Range {
    o: u32,
    n: u32,
}
struct SecGpu {
    slot: u32,
    pos: [i32; 3],
    quads: Range,
    dirs: [u32; 7],
    cut: Range,
    phase: Range,
    detail: Range,
    fluff: Range,
    water: Range,
    sky: bool,
    vit: bool,
}

struct Targets {
    w: u32,
    h: u32,
    ms: wgpu::TextureView,
    ms_depth: wgpu::TextureView,
    scene: wgpu::TextureView,
    hdr: wgpu::TextureView,
    depth1: wgpu::TextureView,
    water_depth: wgpu::TextureView,
    vol: wgpu::TextureView,
    bloom: Vec<(wgpu::TextureView, u32, u32)>,
    bg_depth_src: wgpu::BindGroup,
    bg_scene_tex: wgpu::BindGroup,
    bg_copy: wgpu::BindGroup,
    bg_vol: wgpu::BindGroup,
    bg_bright: wgpu::BindGroup,
    bg_bloom: Vec<wgpu::BindGroup>,
    bg_final: wgpu::BindGroup,
    ldr_tex: wgpu::Texture,
    ldr: wgpu::TextureView,
    bg_blit: wgpu::BindGroup,
    ow: u32,
    oh: u32,
}

pub struct Model {
    v: Range,
    pub verts: Vec<EV>,
}

pub struct Renderer {
    en_vol: VecDeque<wgpu::SubmissionIndex>,
    pub dev: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter_name: String,
    /// aucune carte graphique : le processeur dessine, très lentement
    pub logiciel: bool,
    globals: wgpu::Buffer,
    bg0: wgpu::BindGroup,
    bg1: wgpu::BindGroup,
    bg_shadow: wgpu::BindGroup,
    casc_bg: wgpu::BindGroup,
    casc_buf: wgpu::Buffer,
    shadow_views: Vec<wgpu::TextureView>,
    vit_views: Vec<wgpu::TextureView>,
    /// la carte des vitraux porte de la couleur
    vit_on: bool,
    tint_tex: wgpu::Texture,
    orgs: wgpu::Buffer,
    quads: Arena,
    detail: Arena,
    models: Arena,
    index: wgpu::Buffer,
    far_index: wgpu::Buffer,
    far_n: u32,
    secs: FxHashMap<(i32, i32, usize), SecGpu>,
    slots: Vec<u32>,
    far: FxHashMap<(i32, i32), (wgpu::Buffer, wgpu::Buffer, f32, f32)>,
    pub model_list: Vec<Model>,
    /// modèle de chaque objet (clé : identifiant | forme << 16)
    pub item_models: FxHashMap<u32, usize>,
    pub rigs: Vec<Vec<usize>>,
    pub nef_models: Vec<usize>,
    inst: wgpu::Buffer,
    part_buf: wgpu::Buffer,
    ident: wgpu::Buffer,
    ui_buf: wgpu::Buffer,
    ui_u: wgpu::Buffer,
    ui_tex: Option<wgpu::Texture>,
    ui_bg: Option<wgpu::BindGroup>,
    ui_bgl: wgpu::BindGroupLayout,
    bgl_post: wgpu::BindGroupLayout,
    bgl_scene: wgpu::BindGroupLayout,
    bgl_ms: wgpu::BindGroupLayout,
    p: Pipes,
    t: Option<Targets>,
    pub scale: f32,
    pub shadows: bool,
    pub stats: [usize; 3],
    pub format: wgpu::TextureFormat,
}
struct Pipes {
    opaque: wgpu::RenderPipeline,
    cut: wgpu::RenderPipeline,
    phase: wgpu::RenderPipeline,
    detail: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    far: wgpu::RenderPipeline,
    ent: wgpu::RenderPipeline,
    water: wgpu::RenderPipeline,
    sh_quad: wgpu::RenderPipeline,
    sh_cut: wgpu::RenderPipeline,
    sh_phase: wgpu::RenderPipeline,
    sh_detail: wgpu::RenderPipeline,
    sh_ent: wgpu::RenderPipeline,
    sh_vit: wgpu::RenderPipeline,
    depth_res: wgpu::RenderPipeline,
    copy: wgpu::RenderPipeline,
    vol: wgpu::RenderPipeline,
    bright: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    fin: wgpu::RenderPipeline,
    ui: wgpu::RenderPipeline,
    blit: wgpu::RenderPipeline,
}

fn tex_entry(b: u32, dim: wgpu::TextureViewDimension, st: wgpu::TextureSampleType, ms: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: b, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, count: None,
        ty: wgpu::BindingType::Texture { sample_type: st, view_dimension: dim, multisampled: ms },
    }
}
fn samp_entry(b: u32, t: wgpu::SamplerBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding: b, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, count: None, ty: wgpu::BindingType::Sampler(t) }
}
fn buf_entry(b: u32, ty: wgpu::BufferBindingType, dynamic: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: b, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, count: None,
        ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: dynamic, min_binding_size: None },
    }
}

impl Renderer {
    pub fn instance() -> wgpu::Instance {
        let b = match std::env::var("FANAL_API").as_deref() {
            // « logiciel » : DirectX 12 sans carte graphique, comme sur les machines de GitHub
            Ok("dx12" | "logiciel") => wgpu::Backends::DX12,
            // Vulkan et DirectX 12 sous Windows, Metal sous macOS
            _ => wgpu::Backends::PRIMARY,
        };
        wgpu::Instance::new(&wgpu::InstanceDescriptor { backends: b, ..Default::default() })
    }
    pub fn new(inst: &wgpu::Instance, surface: Option<&wgpu::Surface>) -> Result<Renderer, String> {
        let adapter = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance, compatible_surface: surface, force_fallback_adapter: std::env::var("FANAL_API").is_ok_and(|v| v == "logiciel"),
        })).ok_or("aucune carte graphique compatible Vulkan, DirectX 12 ou Metal")?;
        let lim = adapter.limits();
        let storage = lim.max_storage_buffer_binding_size.min(192 << 20);
        let (dev, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: None,
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits { max_storage_buffer_binding_size: storage, max_buffer_size: 256 << 20, max_texture_dimension_2d: 8192, ..Default::default() },
            memory_hints: wgpu::MemoryHints::Performance,
        }, None)).map_err(|e| e.to_string())?;
        let info = adapter.get_info();
        let format = surface.map_or(LDR, |s| {
            let c = s.get_capabilities(&adapter);
            c.formats.iter().copied().find(|f| f.is_srgb()).unwrap_or(c.formats[0])
        });
        use wgpu::{BufferUsages as BU, SamplerBindingType as SB, TextureSampleType as TS, TextureViewDimension as TD};
        let fl = TS::Float { filterable: true };
        let nf = TS::Float { filterable: false };
        let bgl = |label, e: &[wgpu::BindGroupLayoutEntry]| dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: e });
        let bgl0 = bgl("g0", &[
            buf_entry(0, wgpu::BufferBindingType::Uniform, false),
            tex_entry(1, TD::D2Array, fl, false),
            tex_entry(2, TD::D2Array, fl, false),
            samp_entry(3, SB::Filtering),
            tex_entry(4, TD::D2, fl, false),
            samp_entry(5, SB::Filtering),
        ]);
        let ro = wgpu::BufferBindingType::Storage { read_only: true };
        let bgl1 = bgl("g1", &[buf_entry(0, ro, false), buf_entry(1, ro, false)]);
        let bgl_sh = bgl("ombre", &[tex_entry(0, TD::D2Array, TS::Depth, false), samp_entry(1, SB::Comparison), tex_entry(2, TD::D2Array, fl, false)]);
        let bgl_casc = bgl("cascade", &[buf_entry(0, wgpu::BufferBindingType::Uniform, true)]);
        let bgl_scene = bgl("scene", &[tex_entry(0, TD::D2, fl, false), tex_entry(1, TD::D2, nf, false)]);
        let bgl_post = bgl("post", &[tex_entry(0, TD::D2, fl, false), tex_entry(1, TD::D2, fl, false), tex_entry(2, TD::D2, fl, false)]);
        let bgl_vol = bgl("vol", &[tex_entry(0, TD::D2, nf, false), tex_entry(1, TD::D2, fl, false), tex_entry(2, TD::D2, fl, false)]);
        let bgl_ms = bgl("ms", &[tex_entry(0, TD::D2, TS::Depth, true)]);
        let ui_bgl = bgl("ui", &[buf_entry(0, wgpu::BufferBindingType::Uniform, false), tex_entry(1, TD::D2, fl, false), samp_entry(2, SB::Filtering)]);

        let mkbuf = |label, size, usage| dev.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: usage | BU::COPY_DST, mapped_at_creation: false });
        let globals = mkbuf("globals", std::mem::size_of::<Globals>() as u64, BU::UNIFORM);
        // textures procédurales
        let (ma, mb) = crate::textures::build();
        let mktex = |m: &crate::textures::Mips, f| {
            let levels = m.levels[0].len() as u32;
            let mut data = vec![];
            for l in &m.levels {
                for v in l {
                    data.extend_from_slice(v);
                }
            }
            let n = crate::textures::N as u32;
            dev.create_texture_with_data(&queue, &wgpu::TextureDescriptor {
                label: Some("blocs"), size: wgpu::Extent3d { width: n, height: n, depth_or_array_layers: tx::COUNT as u32 },
                mip_level_count: levels, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: f,
                usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[],
            }, wgpu::util::TextureDataOrder::LayerMajor, &data).create_view(&wgpu::TextureViewDescriptor { dimension: Some(TD::D2Array), ..Default::default() })
        };
        let va = mktex(&ma, wgpu::TextureFormat::Rgba8UnormSrgb);
        let vb = mktex(&mb, wgpu::TextureFormat::Rgba8Unorm);
        let tint_tex = dev.create_texture(&wgpu::TextureDescriptor {
            label: Some("teintes"), size: wgpu::Extent3d { width: 256, height: 256, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[],
        });
        let samp = |addr, aniso, cmp| dev.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: addr, address_mode_v: addr, address_mode_w: addr,
            mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: if cmp { wgpu::FilterMode::Nearest } else { wgpu::FilterMode::Linear },
            anisotropy_clamp: aniso, compare: cmp.then_some(wgpu::CompareFunction::LessEqual), ..Default::default()
        });
        let s_rep = samp(wgpu::AddressMode::Repeat, 8, false);
        let s_cla = samp(wgpu::AddressMode::ClampToEdge, 1, false);
        let s_cmp = samp(wgpu::AddressMode::ClampToEdge, 1, true);
        let bge = |b, r| wgpu::BindGroupEntry { binding: b, resource: r };
        let tv = wgpu::BindingResource::TextureView;
        let bg = |label, l: &wgpu::BindGroupLayout, e: &[wgpu::BindGroupEntry]| dev.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(label), layout: l, entries: e });
        let tint_v = tint_tex.create_view(&Default::default());
        let bg0 = bg("g0", &bgl0, &[
            bge(0, globals.as_entire_binding()), bge(1, tv(&va)), bge(2, tv(&vb)), bge(3, wgpu::BindingResource::Sampler(&s_rep)),
            bge(4, tv(&tint_v)), bge(5, wgpu::BindingResource::Sampler(&s_cla)),
        ]);
        let quads = Arena::new(&dev, "quads", 16, (storage / 16).min(12 << 20), BU::STORAGE);
        let detail = Arena::new(&dev, "details", 16, 15 << 20, BU::VERTEX);
        let models = Arena::new(&dev, "modeles", std::mem::size_of::<EV>() as u64, 1 << 19, BU::VERTEX);
        let orgs = mkbuf("origines", MAX_SEC as u64 * 16, BU::STORAGE);
        let bg1 = bg("g1", &bgl1, &[bge(0, quads.buf.as_entire_binding()), bge(1, orgs.as_entire_binding())]);
        let sh_tex = dev.create_texture(&wgpu::TextureDescriptor {
            label: Some("ombres"), size: wgpu::Extent3d { width: SHADOW, height: SHADOW, depth_or_array_layers: 3 }, mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2, format: DEPTH, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[],
        });
        let shadow_views = (0..3).map(|i| sh_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(TD::D2), base_array_layer: i, array_layer_count: Some(1), ..Default::default() })).collect();
        let sh_v = sh_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(TD::D2Array), ..Default::default() });
        let vit_tex = dev.create_texture(&wgpu::TextureDescriptor {
            label: Some("vitraux"), size: wgpu::Extent3d { width: SHADOW / 2, height: SHADOW / 2, depth_or_array_layers: 2 }, mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2, format: HDR, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[],
        });
        let vit_views = (0..2).map(|i| vit_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(TD::D2), base_array_layer: i, array_layer_count: Some(1), ..Default::default() })).collect();
        let vit_v = vit_tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(TD::D2Array), ..Default::default() });
        let bg_shadow = bg("ombre", &bgl_sh, &[
            bge(0, tv(&sh_v)),
            bge(1, wgpu::BindingResource::Sampler(&s_cmp)),
            bge(2, tv(&vit_v)),
        ]);
        let casc_buf = mkbuf("cascades", 768, BU::UNIFORM);
        let casc_bg = bg("cascade", &bgl_casc, &[bge(0, wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &casc_buf, offset: 0, size: wgpu::BufferSize::new(64) }))]);

        // indices partagés : deux triangles par quad
        let idx: Vec<u32> = (0..1u32 << 17).flat_map(|q| [0, 1, 2, 0, 2, 3].map(|k| q * 4 + k)).collect();
        let index = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("indices"), contents: bytemuck::cast_slice(&idx), usage: BU::INDEX });
        let n = FAR_N as u32;
        let fidx: Vec<u32> = (0..n - 1).flat_map(|j| (0..n - 1).flat_map(move |i| { let a = j * n + i; [a, a + n, a + 1, a + 1, a + n, a + n + 1] })).collect();
        let far_index = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("indices lointains"), contents: bytemuck::cast_slice(&fidx), usage: BU::INDEX });

        // --- pipelines
        let common = include_str!("shaders/common.wgsl");
        let light = include_str!("shaders/light.wgsl");
        let voxel = include_str!("shaders/voxel.wgsl");
        let (vox_main, vox_sh) = voxel.split_once("// --- carte d'ombre").unwrap();
        let module = |label: &str, src: String| dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(src.into()) });
        // la version « ombre » n'a pas accès aux cartes d'ombre : éclairage neutralisé
        let stub = "struct Mat { alb: vec3f, n: vec3f, light: vec4f, ao: f32, emi: f32, gloss: f32, leaf: f32 };\nfn shade(m: Mat, rel: vec3f, gn: vec3f) -> vec3f { return m.alb; }\n";
        let m_vox = module("voxel", format!("{common}{light}{vox_main}"));
        let m_vsh = module("voxel ombre", format!("{common}{stub}{vox_main}{vox_sh}"));
        let m_scene = module("scene", format!("{common}{light}{}", include_str!("shaders/scene.wgsl")));
        let m_esh = module("entites ombre", format!("{common}{}", include_str!("shaders/entsh.wgsl")));
        let m_water = module("eau", format!("{common}{light}{}", include_str!("shaders/water.wgsl")));
        let m_post = module("post", format!("{common}{}", include_str!("shaders/post.wgsl")));
        let m_ui = module("ui", include_str!("shaders/ui.wgsl").into());
        let m_ms = module("profondeur", "@group(0) @binding(0) var t: texture_depth_multisampled_2d;\n@vertex fn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4f { return vec4f(vec2f(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0, 0.0, 1.0); }\n@fragment fn fs(@builtin(position) p: vec4f) -> @location(0) vec4f { return vec4f(textureLoad(t, vec2i(p.xy), 0), 0.0, 0.0, 1.0); }".into());
        let layout = |g: &[&wgpu::BindGroupLayout]| dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: g, push_constant_ranges: &[] });
        let l_main = layout(&[&bgl0, &bgl1, &bgl_sh]);
        let l_sh = layout(&[&bgl0, &bgl1, &bgl_casc]);
        let l_scene = layout(&[&bgl0, &bgl1, &bgl_sh]);
        let l_esh = layout(&[&bgl0, &bgl1, &bgl_casc]);
        let l_water = layout(&[&bgl0, &bgl1, &bgl_sh, &bgl_scene]);
        let l_post = layout(&[&bgl0, &bgl_post]);
        let l_vol = layout(&[&bgl0, &bgl_vol, &bgl_sh]);
        let l_ms = layout(&[&bgl_ms]);
        let l_ui = layout(&[&ui_bgl]);

        let dv_attr = wgpu::vertex_attr_array![0 => Uint16x4, 2 => Uint16x2, 1 => Uint8x2, 3 => Unorm8x2];
        let dv = wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Vertex, attributes: &dv_attr };
        let ev_attr = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Float32x2, 3 => Unorm8x4, 4 => Uint32];
        let ei_attr = wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4, 9 => Float32x4];
        let ev = [
            wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<EV>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &ev_attr },
            wgpu::VertexBufferLayout { array_stride: 80, step_mode: wgpu::VertexStepMode::Instance, attributes: &ei_attr },
        ];
        let far_a = wgpu::vertex_attr_array![0 => Float32x4];
        let far_b = wgpu::vertex_attr_array![1 => Sint32x2];
        let farv = [
            wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Vertex, attributes: &far_a },
            wgpu::VertexBufferLayout { array_stride: 8, step_mode: wgpu::VertexStepMode::Instance, attributes: &far_b },
        ];
        let ui_attr = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4];
        let uiv = [wgpu::VertexBufferLayout { array_stride: 32, step_mode: wgpu::VertexStepMode::Vertex, attributes: &ui_attr }];

        struct Pd<'a> {
            l: &'a wgpu::PipelineLayout,
            m: &'a wgpu::ShaderModule,
            vs: &'a str,
            fs: &'a str,
            v: &'a [wgpu::VertexBufferLayout<'a>],
            fmt: Option<wgpu::TextureFormat>,
            cull: bool,
            /// 0 sans, 1 test+écriture (z inversé), 2 test égal sans écriture, 3 ombre
            depth: u8,
            ms: u32,
            blend: Option<wgpu::BlendState>,
        }
        let trace = cfg!(feature = "robot") && std::env::var("FANAL_TRACE").is_ok();
        let mk = |d: Pd| { if trace { eprintln!("pipeline {} {}", d.vs, d.fs); } dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(d.vs), layout: Some(d.l), cache: None, multiview: None,
            vertex: wgpu::VertexState { module: d.m, entry_point: Some(d.vs), compilation_options: Default::default(), buffers: d.v },
            fragment: (!d.fs.is_empty()).then(|| wgpu::FragmentState {
                module: d.m, entry_point: Some(d.fs), compilation_options: Default::default(),
                targets: if d.fmt.is_some() { std::slice::from_ref(Box::leak(Box::new(d.fmt.map(|f| wgpu::ColorTargetState { format: f, blend: d.blend, write_mask: wgpu::ColorWrites::ALL })))) } else { &[] },
            }),
            primitive: wgpu::PrimitiveState { cull_mode: d.cull.then_some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: (d.depth > 0).then(|| wgpu::DepthStencilState {
                format: DEPTH, depth_write_enabled: d.depth != 2,
                depth_compare: match d.depth { 3 => wgpu::CompareFunction::LessEqual, 2 => wgpu::CompareFunction::GreaterEqual, _ => wgpu::CompareFunction::Greater },
                stencil: Default::default(),
                bias: if d.depth == 3 { wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 } } else { Default::default() },
            }),
            multisample: wgpu::MultisampleState { count: d.ms, ..Default::default() },
        }) };
        let h = Some(HDR);
        let dvs = [dv.clone()];
        let alpha = Some(wgpu::BlendState::ALPHA_BLENDING);
        let addb = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let additive = Some(wgpu::BlendState { color: addb, alpha: addb });
        let post = |fs, fmt, blend| mk(Pd { l: &l_post, m: &m_post, vs: "vs_post", fs, v: &[], fmt: Some(fmt), cull: false, depth: 0, ms: 1, blend });
        let p = Pipes {
            opaque: mk(Pd { l: &l_main, m: &m_vox, vs: "vs_quad", fs: "fs_opaque", v: &[], fmt: h, cull: true, depth: 1, ms: MSAA, blend: None }),
            cut: mk(Pd { l: &l_main, m: &m_vox, vs: "vs_quad", fs: "fs_cut", v: &[], fmt: h, cull: false, depth: 1, ms: MSAA, blend: None }),
            phase: mk(Pd { l: &l_main, m: &m_vox, vs: "vs_quad", fs: "fs_phase", v: &[], fmt: h, cull: false, depth: 1, ms: MSAA, blend: None }),
            detail: mk(Pd { l: &l_main, m: &m_vox, vs: "vs_detail", fs: "fs_cut", v: &dvs, fmt: h, cull: false, depth: 1, ms: MSAA, blend: None }),
            sky: mk(Pd { l: &l_scene, m: &m_scene, vs: "vs_full", fs: "fs_sky", v: &[], fmt: h, cull: false, depth: 2, ms: MSAA, blend: None }),
            far: mk(Pd { l: &l_scene, m: &m_scene, vs: "vs_far", fs: "fs_far", v: &farv, fmt: h, cull: false, depth: 1, ms: MSAA, blend: None }),
            ent: mk(Pd { l: &l_scene, m: &m_scene, vs: "vs_ent", fs: "fs_ent", v: &ev, fmt: h, cull: false, depth: 1, ms: MSAA, blend: None }),
            water: mk(Pd { l: &l_water, m: &m_water, vs: "vs_water", fs: "fs_water", v: &dvs, fmt: h, cull: false, depth: 1, ms: 1, blend: None }),
            sh_quad: mk(Pd { l: &l_sh, m: &m_vsh, vs: "vs_quad_sh", fs: "", v: &[], fmt: None, cull: false, depth: 3, ms: 1, blend: None }),
            sh_cut: mk(Pd { l: &l_sh, m: &m_vsh, vs: "vs_quad_sh", fs: "fs_cut_sh", v: &[], fmt: None, cull: false, depth: 3, ms: 1, blend: None }),
            sh_phase: mk(Pd { l: &l_sh, m: &m_vsh, vs: "vs_phase_sh", fs: "fs_cut_sh", v: &[], fmt: None, cull: false, depth: 3, ms: 1, blend: None }),
            sh_detail: mk(Pd { l: &l_sh, m: &m_vsh, vs: "vs_detail_sh", fs: "fs_cut_sh", v: &dvs, fmt: None, cull: false, depth: 3, ms: 1, blend: None }),
            sh_vit: mk(Pd { l: &l_sh, m: &m_vsh, vs: "vs_vit", fs: "fs_vit", v: &dvs, fmt: h, cull: false, depth: 0, ms: 1, blend: Some(wgpu::BlendState {
                color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Dst, dst_factor: wgpu::BlendFactor::Zero, operation: wgpu::BlendOperation::Add },
                alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Min },
            }) }),
            sh_ent: mk(Pd { l: &l_esh, m: &m_esh, vs: "vs_ent_sh", fs: "", v: &ev, fmt: None, cull: false, depth: 3, ms: 1, blend: None }),
            depth_res: mk(Pd { l: &l_ms, m: &m_ms, vs: "vs", fs: "fs", v: &[], fmt: Some(wgpu::TextureFormat::R32Float), cull: false, depth: 0, ms: 1, blend: None }),
            copy: post("fs_copy", HDR, None),
            vol: mk(Pd { l: &l_vol, m: &m_post, vs: "vs_post", fs: "fs_vol", v: &[], fmt: h, cull: false, depth: 0, ms: 1, blend: None }),
            bright: post("fs_bright", HDR, None),
            down: post("fs_down", HDR, None),
            up: post("fs_up", HDR, additive),
            fin: post("fs_final", LDR, None),
            ui: mk(Pd { l: &l_ui, m: &m_ui, vs: "vs", fs: "fs", v: &uiv, fmt: Some(LDR), cull: false, depth: 0, ms: 1, blend: alpha }),
            blit: post("fs_blit", format, None),
        };
        let inst_b = mkbuf("instances", 80 * 8192, BU::VERTEX);
        let ident = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("identite"), usage: BU::VERTEX | BU::COPY_DST,
            contents: bytemuck::bytes_of(&EInst { m: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]], light: [0.0, 0.0, 0.0, 1.0], tint: [1.0, 1.0, 1.0, -1.0] }),
        });
        let part_buf = mkbuf("particules", 36 * 40000, BU::VERTEX);
        let ui_buf = mkbuf("ui", 32 * 6 * 16000, BU::VERTEX);
        let ui_u = mkbuf("ui taille", 16, BU::UNIFORM);
        let mut r = Renderer {
            adapter_name: format!("{} ({:?})", info.name, info.backend), logiciel: info.device_type == wgpu::DeviceType::Cpu,
            dev, queue, globals, bg0, bg1, bg_shadow, casc_bg, casc_buf, shadow_views, vit_views, vit_on: true, tint_tex, orgs, quads, detail, models, index, far_index,
            far_n: fidx.len() as u32, secs: Default::default(), slots: (0..MAX_SEC as u32).rev().collect(), far: Default::default(), en_vol: Default::default(), model_list: vec![], item_models: Default::default(), rigs: vec![], nef_models: vec![],
            inst: inst_b, part_buf, ident, ui_buf, ui_u, ui_bg: None, ui_tex: None, ui_bgl, bgl_post, bgl_scene, bgl_ms, p, t: None,
            scale: 1.0, shadows: true, stats: [0; 3], format,
        };
        // modèle 0 : cube texturé générique, remplacé au besoin
        r.add_model(vec![]);
        Ok(r)
    }

    pub fn set_ui_atlas(&mut self, size: u32, data: &[u8]) {
        let tex = self.dev.create_texture_with_data(&self.queue, &wgpu::TextureDescriptor {
            label: Some("atlas"), size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1,
            dimension: wgpu::TextureDimension::D2, format: LDR, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[],
        }, wgpu::util::TextureDataOrder::LayerMajor, data);
        let t = tex.create_view(&Default::default());
        self.ui_tex = Some(tex);
        let s = self.dev.create_sampler(&Default::default());
        self.ui_bg = Some(self.dev.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None, layout: &self.ui_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.ui_u.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&t) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&s) },
            ],
        }));
    }
    /// Remplace un rectangle de l'atlas d'interface.
    pub fn ui_patch(&self, x: u32, y: u32, w: u32, h: u32, px: &[u8]) {
        let Some(t) = &self.ui_tex else { return };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: t, mip_level: 0, origin: wgpu::Origin3d { x, y, z: 0 }, aspect: wgpu::TextureAspect::All }, px,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }
    pub fn add_model(&mut self, v: Vec<EV>) -> usize {
        self.model_list.push(Model { v: Range::default(), verts: vec![] });
        let i = self.model_list.len() - 1;
        self.set_model(i, v);
        i
    }
    /// Remplace la géométrie d'un modèle (aéronefs).
    pub fn set_model(&mut self, i: usize, v: Vec<EV>) {
        self.models.release(self.model_list[i].v);
        let r = self.models.alloc(&self.queue, &v);
        let plein = r.n == 0 && !v.is_empty();
        self.model_list[i] = Model { v: r, verts: v };
        if plein { self.grow_models(); }
    }
    /// Réserve pleine : on la double et on y renvoie tous les modèles, sans quoi le dernier venu serait invisible.
    fn grow_models(&mut self) {
        let used: usize = self.model_list.iter().map(|m| m.verts.len()).sum();
        let stride = self.models.stride;
        let max = (self.dev.limits().max_buffer_size / stride) as u32;
        let cap = (used as u32).max(self.models.cap).saturating_mul(2).min(max);
        self.models = Arena::new(&self.dev, "modeles", stride, cap, wgpu::BufferUsages::VERTEX);
        for m in &mut self.model_list { m.v = self.models.alloc(&self.queue, &m.verts); }
    }
    /// Vrai si toute la géométrie du modèle est bien sur la carte graphique.
    pub fn model_ready(&self, i: usize) -> bool {
        let m = &self.model_list[i];
        !m.verts.is_empty() && m.v.n as usize == m.verts.len()
    }

    pub fn clear_world(&mut self) {
        let k: Vec<_> = self.secs.keys().copied().collect();
        for k in k {
            self.drop_sec(k);
        }
        self.far.clear();
    }
    fn drop_sec(&mut self, k: (i32, i32, usize)) {
        if let Some(s) = self.secs.remove(&k) {
            for r in [s.quads, s.cut, s.phase] {
                self.quads.release(r);
            }
            for r in [s.detail, s.fluff, s.water] {
                self.detail.release(r);
            }
            self.slots.push(s.slot);
        }
    }
    pub fn unload(&mut self, x: i32, z: i32) {
        for s in 0..NS {
            self.drop_sec((x, z, s));
        }
    }
    pub fn upload(&mut self, x: i32, z: i32, s: usize, m: &MeshOut) {
        self.drop_sec((x, z, s));
        if m.quads.is_empty() && m.cut.is_empty() && m.phase.is_empty() && m.detail.is_empty() && m.fluff.is_empty() && m.water.is_empty() {
            return;
        }
        let Some(slot) = self.slots.pop() else { return };
        let pos = [x * CS, s as i32 * CS, z * CS];
        self.queue.write_buffer(&self.orgs, slot as u64 * 16, bytemuck::cast_slice(&[pos[0], pos[1], pos[2], 0]));
        let q = &self.queue;
        let g = SecGpu {
            slot, pos, dirs: m.dirs, sky: m.sky, vit: m.vit,
            quads: self.quads.alloc(q, &m.quads), cut: self.quads.alloc(q, &m.cut), phase: self.quads.alloc(q, &m.phase),
            detail: self.detail.alloc(q, &m.detail), fluff: self.detail.alloc(q, &m.fluff), water: self.detail.alloc::<DV>(q, &m.water),
        };
        self.secs.insert((x, z, s), g);
    }
    pub fn upload_tint(&self, x: i32, z: i32, t: &[[u8; 4]]) {
        if t.len() != 64 {
            return;
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &self.tint_tex, mip_level: 0, origin: wgpu::Origin3d { x: (x & 31) as u32 * 8, y: (z & 31) as u32 * 8, z: 0 }, aspect: wgpu::TextureAspect::All },
            bytemuck::cast_slice(t),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(32), rows_per_image: None },
            wgpu::Extent3d { width: 8, height: 8, depth_or_array_layers: 1 },
        );
    }
    pub fn upload_far(&mut self, x: i32, z: i32, v: &[[f32; 4]]) {
        use wgpu::BufferUsages as BU;
        let b = self.dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("lointain"), contents: bytemuck::cast_slice(v), usage: BU::VERTEX });
        let o = self.dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("lointain o"), contents: bytemuck::cast_slice(&[x, z]), usage: BU::VERTEX });
        let (lo, hi) = v.iter().fold((999.0f32, 0.0f32), |a, p| (a.0.min(p[0]), a.1.max(p[0])));
        self.far.insert((x, z), (b, o, lo, hi.max(73.0)));
    }
    pub fn trim_far(&mut self, cx: i32, cz: i32, r: i32) -> Vec<(i32, i32)> {
        let out: Vec<_> = self.far.keys().copied().filter(|k| (k.0 - cx).abs() > r || (k.1 - cz).abs() > r).collect();
        for k in &out {
            self.far.remove(k);
        }
        out
    }

    fn make_targets(&mut self, ow: u32, oh: u32) {
        let w = ((ow as f32 * self.scale) as u32).max(16);
        let h = ((oh as f32 * self.scale) as u32).max(16);
        if let Some(t) = &self.t {
            if t.w == w && t.h == h && t.ow == ow && t.oh == oh {
                return;
            }
        }
        use wgpu::TextureUsages as TU;
        let d = &self.dev;
        let tex = |label, w: u32, h: u32, f, ms, u| d.create_texture(&wgpu::TextureDescriptor {
            label: Some(label), size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: ms,
            dimension: wgpu::TextureDimension::D2, format: f, usage: TU::RENDER_ATTACHMENT | u, view_formats: &[],
        });
        let v = |t: &wgpu::Texture| t.create_view(&Default::default());
        let ms = v(&tex("ms", w, h, HDR, MSAA, TU::empty()));
        let ms_depth = v(&tex("ms z", w, h, DEPTH, MSAA, TU::TEXTURE_BINDING));
        let scene = v(&tex("scene", w, h, HDR, 1, TU::TEXTURE_BINDING));
        let hdr = v(&tex("hdr", w, h, HDR, 1, TU::TEXTURE_BINDING));
        let depth1 = v(&tex("z", w, h, wgpu::TextureFormat::R32Float, 1, TU::TEXTURE_BINDING));
        let water_depth = v(&tex("eau z", w, h, DEPTH, 1, TU::empty()));
        let vol = v(&tex("vol", w / 2, h / 2, HDR, 1, TU::TEXTURE_BINDING));
        let mut bloom = vec![];
        let (mut bw, mut bh) = (w / 2, h / 2);
        for _ in 0..6 {
            bloom.push((v(&tex("flou", bw, bh, HDR, 1, TU::TEXTURE_BINDING)), bw, bh));
            bw = (bw / 2).max(1);
            bh = (bh / 2).max(1);
        }
        let ldr_tex = tex("ldr", ow, oh, LDR, 1, TU::TEXTURE_BINDING | TU::COPY_SRC);
        let ldr = v(&ldr_tex);
        let bg = |l: &wgpu::BindGroupLayout, vs: &[&wgpu::TextureView]| {
            let e: Vec<_> = vs.iter().enumerate().map(|(i, v)| wgpu::BindGroupEntry { binding: i as u32, resource: wgpu::BindingResource::TextureView(v) }).collect();
            d.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: l, entries: &e })
        };
        let bgl_vol = self.p.vol.get_bind_group_layout(1);
        self.t = Some(Targets {
            bg_depth_src: bg(&self.bgl_ms, &[&ms_depth]),
            bg_scene_tex: bg(&self.bgl_scene, &[&scene, &depth1]),
            bg_copy: bg(&self.bgl_post, &[&scene, &scene, &scene]),
            bg_vol: bg(&bgl_vol, &[&depth1, &scene, &scene]),
            bg_bright: bg(&self.bgl_post, &[&hdr, &hdr, &hdr]),
            bg_bloom: bloom.iter().map(|b| bg(&self.bgl_post, &[&b.0, &b.0, &b.0])).collect(),
            bg_final: bg(&self.bgl_post, &[&hdr, &vol, &bloom[0].0]),
            bg_blit: bg(&self.bgl_post, &[&ldr, &ldr, &ldr]),
            w, h, ow, oh, ms, ms_depth, scene, hdr, depth1, water_depth, vol, bloom, ldr_tex, ldr,
        });
    }

    /// Dessine une image complète dans la cible LDR interne, puis la recopie vers `out`.
    pub fn draw(&mut self, f: &Frame, ow: u32, oh: u32, out: Option<&wgpu::TextureView>) {
        self.make_targets(ow, oh);
        let t = self.t.as_ref().unwrap();
        let aspect = t.w as f32 / t.h as f32;
        let ci = f.cam.pos.floor();
        let cf = (f.cam.pos - ci).as_vec3();
        let near = 0.06;
        // z inversé, plan lointain à l'infini
        let fy = 1.0 / (f.cam.fov * 0.5).tan();
        let proj = Mat4::from_cols(Vec4::new(fy / aspect, 0.0, 0.0, 0.0), Vec4::new(0.0, fy, 0.0, 0.0), Vec4::new(0.0, 0.0, 0.0, -1.0), Vec4::new(0.0, 0.0, near, 0.0));
        let vp = proj * f.cam.view();

        // --- cascades d'ombre, calées au texel près sur le monde
        let splits = [22.0f32, 72.0, 230.0];
        let l = f.sky.light.normalize();
        let up = if l.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        let right = up.cross(l).normalize();
        let upv = l.cross(right);
        let cam = f.cam.pos;
        let casc: [Mat4; 3] = std::array::from_fn(|i| {
            let r = splits[i] * 1.06;
            // décale le centre vers l'avant : moins de texels perdus derrière la caméra
            let c = f.cam.dir() * splits[i] * 0.0;
            let texel = 2.0 * r / SHADOW as f32;
            let (rd, ud) = (right.as_dvec3(), upv.as_dvec3());
            let cx = (cam.dot(rd) as f64 + c.dot(right) as f64) / texel as f64;
            let cy = (cam.dot(ud) as f64 + c.dot(upv) as f64) / texel as f64;
            let ox = ((cx - cx.floor()) * texel as f64) as f32 - c.dot(right);
            let oy = ((cy - cy.floor()) * texel as f64) as f32 - c.dot(upv);
            let zr = r.max(160.0) + 90.0;
            Mat4::from_cols(
                Vec4::new(right.x / r, upv.x / r, -l.x / (2.0 * zr), 0.0),
                Vec4::new(right.y / r, upv.y / r, -l.y / (2.0 * zr), 0.0),
                Vec4::new(right.z / r, upv.z / r, -l.z / (2.0 * zr), 0.0),
                Vec4::new(ox / r, oy / r, 0.5, 1.0),
            )
        });
        let s = &f.sky;
        let mut lamps = [Vec4::ZERO; 16];
        for (a, b) in lamps.iter_mut().zip(&f.lamps) {
            *a = *b;
        }
        let v4 = |v: Vec3, w: f32| v.extend(w);
        let g = Globals {
            vp, ivp: vp.inverse(), cam_i: [ci.x as i32, ci.y as i32, ci.z as i32, 0], cam_f: v4(cf, f.time),
            sun: v4(l, (1.0 - s.night) * (s.sun.y * 3.0).clamp(0.0, 1.0)), sun_col: v4(s.light_col, 0.0), zen: v4(s.zen, 0.0), hor: v4(s.hor, 0.0), glow: v4(s.glow, s.night),
            amb: v4(s.amb, 0.0), fog: Vec4::new(1.0, 1.0, 1.0, s.fog), casc, casc_d: Vec4::new(splits[0], splits[1], splits[2], 0.0),
            lantern: f.lantern.map_or(Vec4::ZERO, |l| v4(l.0, l.1)), lantern_col: f.lantern.map_or(Vec4::ZERO, |l| v4(l.2, 0.0)),
            misc: Vec4::new(t.w as f32, t.h as f32, f.underwater as u32 as f32, f.exposure),
            ink: Vec4::new(f.ink.x - cam.y as f32, f.ink.y, f.ink.z, s.moon_phase), moon: v4(-s.sun, s.spin), sund: v4(s.sun, 0.0),
            extra: Vec4::new(f.far_cut, f.hurt, s.clouds, f.frost), lamps, beacons: f.beacons, wx: f.wx, betes: f.betes,
        };
        self.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&g));
        for (i, c) in casc.iter().enumerate() {
            self.queue.write_buffer(&self.casc_buf, i as u64 * 256, bytemuck::bytes_of(c));
        }

        // --- instances d'entités
        let mut inst: Vec<EInst> = vec![];
        let mut calls: Vec<(usize, u32, u32)> = vec![];
        let mut batch = |list: &[(usize, EInst)]| {
            let mut idx: Vec<usize> = (0..list.len()).collect();
            idx.sort_by_key(|i| list[*i].0);
            for i in idx {
                if inst.len() >= 8192 {
                    break;
                }
                let (m, e) = &list[i];
                inst.push(*e);
                let n = inst.len() as u32;
                match calls.last_mut() {
                    Some(c) if c.0 == *m => c.2 = n,
                    _ => calls.push((*m, n - 1, n)),
                }
            }
            calls.len()
        };
        let n_ent = batch(&f.ents);
        // évite de fusionner un appel du monde avec un appel de la vue
        let view_calls: Vec<(usize, u32, u32)> = {
            let mut v = vec![];
            for (m, e) in &f.view_ents {
                inst.push(*e);
                v.push((*m, inst.len() as u32 - 1, inst.len() as u32));
            }
            v
        };
        let calls = &calls[..n_ent];
        if !inst.is_empty() {
            self.queue.write_buffer(&self.inst, 0, bytemuck::cast_slice(&inst[..inst.len().min(8192)]));
        }
        let np = f.parts.len().min(40000) / 6 * 6;
        if np > 0 {
            self.queue.write_buffer(&self.part_buf, 0, bytemuck::cast_slice(&f.parts[..np]));
        }
        let nu = f.ui.len().min(6 * 16000);
        if nu > 0 {
            self.queue.write_buffer(&self.ui_buf, 0, bytemuck::cast_slice(&f.ui[..nu]));
        }
        self.queue.write_buffer(&self.ui_u, 0, bytemuck::cast_slice(&[ow as f32, oh as f32, 0.0, 0.0]));

        // --- visibilité
        let rows = [vp.row(0), vp.row(1), vp.row(3)];
        let planes = [rows[2] + rows[0], rows[2] - rows[0], rows[2] + rows[1], rows[2] - rows[1]];
        let hs = CS as f32 * 0.5;
        let mut vis: Vec<(&SecGpu, Vec3, f32)> = vec![];
        let mut all: Vec<(&SecGpu, Vec3)> = vec![];
        for s in self.secs.values() {
            let c = Vec3::new((s.pos[0] as f64 - cam.x) as f32 + hs, (s.pos[1] as f64 - cam.y) as f32 + hs, (s.pos[2] as f64 - cam.z) as f32 + hs);
            all.push((s, c));
            let dist = c.length();
            if !s.sky && dist > 110.0 {
                continue;
            }
            // marge pour les feuillages qui débordent
            let e = hs + 1.0;
            if planes.iter().all(|p| p.x * c.x + p.y * c.y + p.z * c.z + p.w + e * (p.x.abs() + p.y.abs() + p.z.abs()) > 0.0) {
                vis.push((s, c, dist));
            }
        }
        vis.sort_by(|a, b| a.2.total_cmp(&b.2));
        self.stats = [vis.len(), all.len(), 0];

        let mut enc = self.dev.create_command_encoder(&Default::default());
        let dq = |p: &mut wgpu::RenderPass, r: Range, slot: u32| {
            if r.n > 0 {
                p.draw_indexed(0..r.n.min(1 << 17) * 6, r.o as i32 * 4, slot..slot + 1);
            }
        };
        let dd = |p: &mut wgpu::RenderPass, r: Range, slot: u32| {
            if r.n > 0 {
                p.draw_indexed(0..(r.n / 4).min(1 << 17) * 6, r.o as i32, slot..slot + 1);
            }
        };
        for i in 0..3 {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ombre"), color_attachments: &[], timestamp_writes: None, occlusion_query_set: None,
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_views[i], stencil_ops: None, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                }),
            });
            if !self.shadows || s.light_col.length() < 0.002 {
                continue;
            }
            let r = splits[i] * 1.06;
            let list: Vec<&(&SecGpu, Vec3)> = all.iter().filter(|(s, c)| {
                let (x, y) = (c.dot(right), c.dot(upv));
                s.sky && x.abs() < r + 28.0 && y.abs() < r + 28.0 && c.dot(l) > -(r + 60.0)
            }).collect();
            p.set_bind_group(0, &self.bg0, &[]);
            p.set_bind_group(1, &self.bg1, &[]);
            p.set_bind_group(2, &self.casc_bg, &[i as u32 * 256]);
            p.set_index_buffer(self.index.slice(..), wgpu::IndexFormat::Uint32);
            p.set_pipeline(&self.p.sh_quad);
            for (s, _) in &list {
                dq(&mut p, s.quads, s.slot);
            }
            p.set_pipeline(&self.p.sh_cut);
            for (s, _) in &list {
                dq(&mut p, s.cut, s.slot);
            }
            p.set_pipeline(&self.p.sh_phase);
            for (s, _) in &list {
                dq(&mut p, s.phase, s.slot);
            }
            p.set_pipeline(&self.p.sh_detail);
            p.set_vertex_buffer(0, self.detail.buf.slice(..));
            for (s, _) in &list {
                if i < 2 {
                    dd(&mut p, s.detail, s.slot);
                }
                if i < 1 {
                    dd(&mut p, s.fluff, s.slot);
                }
            }
            if i < 2 && !calls.is_empty() {
                p.set_pipeline(&self.p.sh_ent);
                p.set_vertex_buffer(0, self.models.buf.slice(..));
                p.set_vertex_buffer(1, self.inst.slice(..));
                for (m, a, b) in calls {
                    let v = self.model_list[*m].v;
                    p.draw(v.o..v.o + v.n, *a..*b);
                }
            }
        }
        // --- couleur des vitraux sur la lumière du soleil
        let vit = self.shadows && s.light_col.length() >= 0.002 && all.iter().any(|(s, _)| s.vit);
        if vit || self.vit_on {
            self.vit_on = vit;
            for i in 0..2 {
                let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("vitraux"), timestamp_writes: None, occlusion_query_set: None, depth_stencil_attachment: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &self.vit_views[i], resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::WHITE), store: wgpu::StoreOp::Store } })],
                });
                if !vit { continue; }
                p.set_bind_group(0, &self.bg0, &[]);
                p.set_bind_group(1, &self.bg1, &[]);
                p.set_bind_group(2, &self.casc_bg, &[i as u32 * 256]);
                p.set_index_buffer(self.index.slice(..), wgpu::IndexFormat::Uint32);
                p.set_vertex_buffer(0, self.detail.buf.slice(..));
                p.set_pipeline(&self.p.sh_vit);
                for (s, _) in all.iter().filter(|(s, c)| s.vit && c.length() < 160.0) { dd(&mut p, s.water, s.slot); }
            }
        }
        // --- scène opaque multi-échantillonnée
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"), timestamp_writes: None, occlusion_query_set: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &t.ms, resolve_target: Some(&t.scene), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.ms_depth, stencil_ops: None, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }) }),
            });
            p.set_bind_group(0, &self.bg0, &[]);
            p.set_bind_group(1, &self.bg1, &[]);
            p.set_bind_group(2, &self.bg_shadow, &[]);
            // main et objet tenu : tranche de profondeur réservée tout devant
            if !view_calls.is_empty() {
                p.set_viewport(0.0, 0.0, t.w as f32, t.h as f32, 0.9, 1.0);
                p.set_pipeline(&self.p.ent);
                p.set_vertex_buffer(0, self.models.buf.slice(..));
                p.set_vertex_buffer(1, self.inst.slice(..));
                for (m, a, b) in &view_calls {
                    let v = self.model_list[*m].v;
                    p.draw(v.o..v.o + v.n, *a..*b);
                }
                p.set_viewport(0.0, 0.0, t.w as f32, t.h as f32, 0.0, 1.0);
            }
            p.set_index_buffer(self.index.slice(..), wgpu::IndexFormat::Uint32);
            p.set_pipeline(&self.p.opaque);
            for (s, c, _) in &vis {
                if s.quads.n == 0 {
                    continue;
                }
                // ne dessine que les faces tournées vers la caméra
                let show = [-c.x > -hs, -c.x < hs, -c.y > -hs, -c.y < hs, -c.z > -hs, -c.z < hs];
                let mut k = 0;
                while k < 6 {
                    if !show[k] {
                        k += 1;
                        continue;
                    }
                    let a = k;
                    while k < 6 && show[k] {
                        k += 1;
                    }
                    let (o, e) = (s.dirs[a], s.dirs[k]);
                    if e > o {
                        dq(&mut p, Range { o: s.quads.o + o, n: e - o }, s.slot);
                    }
                }
            }
            p.set_pipeline(&self.p.cut);
            for (s, _, _) in &vis {
                dq(&mut p, s.cut, s.slot);
            }
            p.set_pipeline(&self.p.phase);
            for (s, _, d) in &vis {
                if *d < 200.0 {
                    dq(&mut p, s.phase, s.slot);
                }
            }
            p.set_pipeline(&self.p.detail);
            p.set_vertex_buffer(0, self.detail.buf.slice(..));
            for (s, _, d) in &vis {
                if *d < 300.0 {
                    dd(&mut p, s.detail, s.slot);
                }
                if *d < 210.0 {
                    dd(&mut p, s.fluff, s.slot);
                }
            }
            p.set_pipeline(&self.p.ent);
            p.set_vertex_buffer(0, self.models.buf.slice(..));
            p.set_vertex_buffer(1, self.inst.slice(..));
            for (m, a, b) in calls {
                let v = self.model_list[*m].v;
                p.draw(v.o..v.o + v.n, *a..*b);
            }
            if np > 0 {
                p.set_vertex_buffer(0, self.part_buf.slice(..));
                p.set_vertex_buffer(1, self.ident.slice(..));
                p.draw(0..np as u32, 0..1);
            }
            p.set_pipeline(&self.p.far);
            p.set_index_buffer(self.far_index.slice(..), wgpu::IndexFormat::Uint32);
            for (k, (b, o, lo, hi)) in &self.far {
                let ft = FAR_TILE as f64;
                let c = Vec3::new((k.0 as f64 * ft - cam.x + ft * 0.5) as f32, (*lo + *hi) * 0.5 - cam.y as f32, (k.1 as f64 * ft - cam.z + ft * 0.5) as f32);
                let e = Vec3::new(ft as f32 * 0.5, (*hi - *lo) * 0.5 + 2.0, ft as f32 * 0.5);
                if (c.x.abs() + 128.0).hypot(c.z.abs() + 128.0) < f.far_cut {
                    continue;
                }
                if planes.iter().all(|p| p.x * c.x + p.y * c.y + p.z * c.z + p.w + e.x * p.x.abs() + e.y * p.y.abs() + e.z * p.z.abs() > 0.0) {
                    p.set_vertex_buffer(0, b.slice(..));
                    p.set_vertex_buffer(1, o.slice(..));
                    p.draw_indexed(0..self.far_n, 0, 0..1);
                }
            }
            p.set_pipeline(&self.p.sky);
            p.draw(0..3, 0..1);
        }
        let pass = |enc: &mut wgpu::CommandEncoder, label, view: &wgpu::TextureView, load: bool, pipe: &wgpu::RenderPipeline, groups: &[&wgpu::BindGroup]| {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label), timestamp_writes: None, occlusion_query_set: None, depth_stencil_attachment: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view, resolve_target: None, ops: wgpu::Operations { load: if load { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) }, store: wgpu::StoreOp::Store } })],
            });
            p.set_pipeline(pipe);
            for (i, g) in groups.iter().enumerate() {
                p.set_bind_group(i as u32, *g, &[]);
            }
            p.draw(0..3, 0..1);
        };
        pass(&mut enc, "z", &t.depth1, false, &self.p.depth_res, &[&t.bg_depth_src]);
        pass(&mut enc, "copie", &t.hdr, false, &self.p.copy, &[&self.bg0, &t.bg_copy]);
        {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("eau"), timestamp_writes: None, occlusion_query_set: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &t.hdr, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &t.water_depth, stencil_ops: None, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }) }),
            });
            p.set_pipeline(&self.p.water);
            p.set_bind_group(0, &self.bg0, &[]);
            p.set_bind_group(1, &self.bg1, &[]);
            p.set_bind_group(2, &self.bg_shadow, &[]);
            p.set_bind_group(3, &t.bg_scene_tex, &[]);
            p.set_index_buffer(self.index.slice(..), wgpu::IndexFormat::Uint32);
            p.set_vertex_buffer(0, self.detail.buf.slice(..));
            for (s, _, _) in &vis {
                dd(&mut p, s.water, s.slot);
            }
        }
        pass(&mut enc, "volumes", &t.vol, false, &self.p.vol, &[&self.bg0, &t.bg_vol, &self.bg_shadow]);
        pass(&mut enc, "seuil", &t.bloom[0].0, false, &self.p.bright, &[&self.bg0, &t.bg_bright]);
        for i in 1..t.bloom.len() {
            pass(&mut enc, "flou bas", &t.bloom[i].0, false, &self.p.down, &[&self.bg0, &t.bg_bloom[i - 1]]);
        }
        for i in (1..t.bloom.len()).rev() {
            pass(&mut enc, "flou haut", &t.bloom[i - 1].0, true, &self.p.up, &[&self.bg0, &t.bg_bloom[i]]);
        }
        pass(&mut enc, "final", &t.ldr, false, &self.p.fin, &[&self.bg0, &t.bg_final]);
        if let (Some(bg), true) = (&self.ui_bg, nu > 0) {
            let mut p = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui"), timestamp_writes: None, occlusion_query_set: None, depth_stencil_attachment: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &t.ldr, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            });
            p.set_pipeline(&self.p.ui);
            p.set_bind_group(0, bg, &[]);
            p.set_vertex_buffer(0, self.ui_buf.slice(..));
            p.draw(0..nu as u32, 0..1);
        }
        if let Some(o) = out {
            pass(&mut enc, "ecran", o, false, &self.p.blit, &[&self.bg0, &t.bg_blit]);
        }
        // deux images d'avance au plus : une carte trop lente les empilerait en mémoire, avec tout ce qu'elles envoient
        self.en_vol.push_back(self.queue.submit([enc.finish()]));
        if self.en_vol.len() > 2 {
            self.dev.poll(wgpu::Maintain::WaitForSubmissionIndex(self.en_vol.pop_front().unwrap()));
        }
    }

    /// Relit la dernière image rendue (captures).
    pub fn capture(&self) -> (u32, u32, Vec<u8>) {
        let t = self.t.as_ref().unwrap();
        let bpr = (t.ow * 4).div_ceil(256) * 256;
        let b = self.dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (bpr * t.oh) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut e = self.dev.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(
            t.ldr_tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &b, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: None } },
            wgpu::Extent3d { width: t.ow, height: t.oh, depth_or_array_layers: 1 },
        );
        self.queue.submit([e.finish()]);
        b.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        self.dev.poll(wgpu::Maintain::Wait);
        let d = b.slice(..).get_mapped_range();
        let mut out = Vec::with_capacity((t.ow * t.oh * 4) as usize);
        for y in 0..t.oh {
            let o = (y * bpr) as usize;
            out.extend_from_slice(&d[o..o + (t.ow * 4) as usize]);
        }
        for p in out.chunks_exact_mut(4) {
            p[3] = 255;
        }
        (t.ow, t.oh, out)
    }
    pub fn wait(&self) {
        self.dev.poll(wgpu::Maintain::Wait);
    }
}

pub fn save_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Default);
    e.write_header().and_then(|mut w| w.write_image_data(rgba)).map_err(|e| e.to_string())
}

/// Réduit une image par moyenne, cadrée au centre.
pub fn reduire(w: u32, h: u32, px: &[u8], tw: u32, th: u32) -> Vec<u8> {
    let k = (w as f32 / tw as f32).min(h as f32 / th as f32);
    let (ox, oy) = ((w as f32 - tw as f32 * k) * 0.5, (h as f32 - th as f32 * k) * 0.5);
    let mut out = Vec::with_capacity((tw * th * 4) as usize);
    for y in 0..th {
        for x in 0..tw {
            let (x0, y0) = ((ox + x as f32 * k) as u32, (oy + y as f32 * k) as u32);
            let (x1, y1) = (((ox + (x + 1) as f32 * k) as u32).clamp(x0 + 1, w.max(x0 + 1)), ((oy + (y + 1) as f32 * k) as u32).clamp(y0 + 1, h.max(y0 + 1)));
            let (mut s, mut n) = ([0u32; 3], 0);
            for v in y0..y1.min(h) { for u in x0..x1.min(w) {
                let o = ((v * w + u) * 4) as usize;
                for c in 0..3 { s[c] += px[o + c] as u32; }
                n += 1;
            } }
            out.extend([(s[0] / n.max(1)) as u8, (s[1] / n.max(1)) as u8, (s[2] / n.max(1)) as u8, 255]);
        }
    }
    out
}
pub fn load_png(path: &std::path::Path) -> Option<(u32, u32, Vec<u8>)> {
    let mut r = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).ok()?)).read_info().ok()?;
    let mut b = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut b).ok()?;
    if i.color_type != png::ColorType::Rgba || i.bit_depth != png::BitDepth::Eight { return None; }
    b.truncate(i.buffer_size());
    Some((i.width, i.height, b))
}
