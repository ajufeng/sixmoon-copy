//! DLSS Ray Reconstruction's side of the reflections (`SIXMOON_DLSS_RR=1`, off by default):
//! NVIDIA's denoiser takes the place of the title's filters of the reflections.
//!
//! Off by default since 2 December 2026: with it, the picture flickered about six times as much
//! from one frame to the next as with DLSS Super Resolution (trees, the edges of people, cars
//! going by), and as much with the title's filtered reflections kept (`SIXMOON_DLSS_RR_FILTERS=1`):
//! something it is given is not what it expects.
//!
//! The title's chain (`sr_denoising`, once a frame at 1706x960 for a 2560x1440 picture): the
//! rays at half size, then two spatial filters (`CS_SpatialFilter_Std`, `CS_SpatialFilter`)
//! write the reflections at full size into an `R11G11B10_FLOAT` texture (their table 1 at 0x48,
//! unordered); a temporal one (`CS_TemporalResolve2_Opaque`) and a bilateral blur
//! (`CS_BilateralBlur`) follow, and the blur's output (its table 1 at 0x28, `R32_UINT` written
//! as `R9G9B9E5`) is what the lighting passes read. Here:
//!
//! - after the second spatial filter, a pass writes the guides DLSS RR reads, from the
//!   G-buffer in the filter's table 0 (at 0x8e0, the colour, `R8G8B8A8`; at 0xe60, 1 - the
//!   roughness in x and the normal in y, z and w, 12 and 12 bits of octahedral, world space; at
//!   0xa60 the specular colour `s`, the title's reflectance `s² (2 - s²)`): the normal turned into
//!   the camera's space (the camera's rows at table 1 at 0x08, as the rays read them) with the
//!   roughness, the colour, the specular albedo (the split-sum's approximation of the
//!   reflectance at that roughness and angle), and a copy of the filters' output;
//! - after the blur, once DLSS RR runs, a pass writes that copy into the blur's output: the
//!   lighting reads the reflections before the temporal filter and the blur, whose work NVIDIA's
//!   denoiser does with the whole picture.
//!
//! `SIXMOON_DLSS_RR_NOISY=1`: the blur's output is replaced even without DLSS RR (to see the
//! reflections the denoiser gets); `=red`, by red (to see where the lighting reads them).

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::reflect::Range;

/// Whether DLSS Ray Reconstruction is asked for: `SIXMOON_DLSS_RR=1` (off otherwise; see the
/// module's notes), with the reflections traced here.
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::switch::on("SIXMOON_DLSS_RR") && super::reflect::on())
}

/// `SIXMOON_AB=<s>,SIXMOON_DLSS_RR` (diagnostics, with `SIXMOON_DLSS_RR=1`): DLSS RR and Super
/// Resolution with the title's filters in turns, to set the two side by side in one run.
fn ab_off() -> bool {
    #[cfg(any(feature = "diagnostics", feature = "ab"))]
    if crate::ab::pick("SIXMOON_DLSS_RR") == Some(false) {
        return true;
    }
    false
}

fn noisy_always() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SIXMOON_DLSS_RR_NOISY").is_some_and(|v| v == "1" || v == "red"))
}

fn red() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SIXMOON_DLSS_RR_NOISY").is_some_and(|v| v == "red"))
}

/// `SIXMOON_DLSS_RR_FILTERS=1`: the lighting keeps the title's filtered reflections, read once.
fn keep_filters() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::switch::on("SIXMOON_DLSS_RR_FILTERS"))
}

/// The title's second spatial filter of the reflections (`CS_SpatialFilter`).
pub(crate) const SPATIAL: &str = "ff6fdf23ce0b9048";
/// The title's bilateral blur of the reflections (`CS_BilateralBlur`), its last filter.
pub(crate) const BLUR: &str = "dce085c07b9414b6";

/// Frames (as [`crate::queue::presented`] counts them) of the last guides written and of the
/// last upscaling DLSS RR did; 0 none.
static GUIDES_AT: AtomicU64 = AtomicU64::new(0);
static RR_AT: AtomicU64 = AtomicU64::new(0);

/// DLSS RR recorded an upscaling (it reads the guides): the blur's output is replaced from now.
pub(crate) fn denoised() {
    RR_AT.store(crate::queue::presented().max(1), Relaxed);
}

fn recent(at: u64) -> bool {
    at != 0 && crate::queue::presented() <= at + 3
}

/// The guides DLSS RR is given, when written for a recent frame at `render` size: the normal
/// with the roughness in w (camera space), the colour, the specular albedo; all in the unordered
/// access state.
pub(crate) fn guides(render: [u32; 2]) -> Option<[ID3D12Resource; 3]> {
    if !recent(GUIDES_AT.load(Relaxed)) || ab_off() {
        return None;
    }
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let t = state.as_ref()?;
    (t.size == render).then(|| [t.textures[0].clone(), t.textures[1].clone(), t.textures[2].clone()])
}

const SOURCE: &str = r#"
#define GUIDES_RS "DescriptorTable(SRV(t0)), DescriptorTable(SRV(t1)), DescriptorTable(SRV(t2)), DescriptorTable(UAV(u0, numDescriptors = 4)), DescriptorTable(UAV(u4)), SRV(t3), RootConstants(num32BitConstants = 3, b0)"

cbuffer Constants : register(b0) {
    uint width;
    uint height;
    uint camLen;
};

float at(ByteAddressBuffer b, uint offset) { return asfloat(b.Load(offset)); }

Texture2D<float4> colour : register(t0);
Texture2D<float4> packed : register(t1);
Texture2D<float4> specular : register(t2);
ByteAddressBuffer cam : register(t3);
RWTexture2D<float4> normalRoughness : register(u0);
RWTexture2D<float4> albedo : register(u1);
RWTexture2D<float4> specularAlbedo : register(u2);
RWTexture2D<float4> noisy : register(u3);
RWTexture2D<float4> filtered : register(u4);

// The split-sum's reflectance, approximated (Karis, "Physically based shading on mobile").
float3 envBrdf(float3 f0, float roughness, float nv) {
    const float4 c0 = float4(-1, -0.0275, -0.572, 0.022);
    const float4 c1 = float4(1, 0.0425, 1.04, -0.04);
    float4 r = roughness * c0 + c1;
    float a = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
    float2 ab = float2(-1.04, 1.04) * a + r.zw;
    return saturate(f0 * ab.x + ab.y);
}

[RootSignature(GUIDES_RS)]
[numthreads(8, 8, 1)]
void guides(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) return;
    uint2 p = id.xy;
    float4 n4 = packed[p];
    uint3 q = uint3(round(saturate(n4.yzw) * 255));
    uint w = q.x | (q.y << 8) | (q.z << 16);
    float ox = float(w & 0xfff) * (2.0 / 4095.0) - 1;
    float oy = float((w >> 12) & 0xfff) * (2.0 / 4095.0) - 1;
    float z = 1 - abs(ox) - abs(oy);
    float t = saturate(-z);
    float3 n = normalize(float3(ox + (ox >= 0 ? -t : t), oy + (oy >= 0 ? -t : t), z));
    float roughness = saturate(1 - n4.x);
    float3 nv = n;
    float facing = 1;
    if (camLen >= 0x34) {
        float3 right = float3(at(cam, 0x10), at(cam, 0x1c), at(cam, 0x28));
        float3 up = float3(at(cam, 0x14), at(cam, 0x20), at(cam, 0x2c));
        float3 forward = float3(at(cam, 0x18), at(cam, 0x24), at(cam, 0x30));
        float x = (float(p.x) + 0.5) / float(width) * 2 - 1;
        float y = 1 - 2 * (float(p.y) + 0.5) / float(height);
        float3 view = right * x + up * y + forward;
        facing = saturate(dot(n, -normalize(view)));
        nv = float3(dot(n, normalize(right)), dot(n, normalize(up)), dot(n, normalize(forward)));
    }
    float3 s = saturate(specular[p].rgb);
    float3 f0 = s * s * (2 - s * s);
    normalRoughness[p] = float4(nv, roughness);
    albedo[p] = float4(saturate(colour[p].rgb), 1);
    specularAlbedo[p] = float4(envBrdf(f0, roughness, facing), 1);
    noisy[p] = float4(max(filtered[p].rgb, 0), 1);
}

RWTexture2D<float4> copied : register(u0, space1);
RWTexture2D<uint> blurred : register(u1, space1);

// D3D's shared-exponent packing (9 bits of mantissa, exponent bias 15).
uint rgb9e5(float3 c) {
    c = clamp(c, 0, 65408.0);
    float m = max(c.r, max(c.g, c.b));
    int e = max(-16, int(floor(log2(max(m, 1e-30))))) + 16;
    float denom = exp2(float(e - 24));
    if (uint(floor(m / denom + 0.5)) == 512) { denom *= 2; e += 1; }
    uint3 v = uint3(floor(c / denom + 0.5));
    return v.r | (v.g << 9) | (v.b << 18) | (uint(e) << 27);
}

[RootSignature("DescriptorTable(UAV(u0, space = 1)), DescriptorTable(UAV(u1, space = 1)), RootConstants(num32BitConstants = 3, b0)")]
[numthreads(8, 8, 1)]
void blur(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) return;
    // (`camLen` here: 1 paints the reflections red, to see where the lighting reads them.)
    blurred[id.xy] = rgb9e5(camLen == 1 ? float3(60000, 0, 0) : copied[id.xy].rgb);
}
"#;

struct Pass {
    guides: (ID3D12RootSignature, ID3D12PipelineState),
    blur: (ID3D12RootSignature, ID3D12PipelineState),
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above; only read after it is made.
unsafe impl Sync for Pass {}

fn make(device: &ID3D12Device) -> Option<Pass> {
    let one = |entry: &str| -> Option<(ID3D12RootSignature, ID3D12PipelineState)> {
        let code = crate::hlsl::dxc_compile_for("dlss rr", SOURCE, entry, "cs_6_6")
            .inspect_err(|e| tracing::warn!(error = %e, entry, "dlss rr: a pass did not compile (DXC with shader model 6.6)"))
            .ok()?;
        // SAFETY: the code's own bytes, with its root signature; plain creations.
        unsafe {
            let root: ID3D12RootSignature = device.CreateRootSignature(0, &code).ok()?;
            let pso = device
                .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                    ..Default::default()
                })
                .inspect_err(|e| tracing::warn!(error = %e, entry, "dlss rr: a pipeline was refused"))
                .ok()?;
            Some((root, pso))
        }
    };
    Some(Pass { guides: one("guides")?, blur: one("blur")? })
}

fn pass() -> Option<&'static Pass> {
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    PASS.get_or_init(|| crate::host::host().and_then(|h| make(&h.device))).as_ref()
}

/// Our textures (the guides and the copy of the filters' output) and their views.
struct Textures {
    size: [u32; 2],
    /// Normal and roughness, colour, specular albedo, the copy: unordered access always.
    textures: [ID3D12Resource; 4],
    /// Made again for each new size.
    generation: u64,
    /// For each view heap seen (its id), the first of four dynamic slots viewing them, and the
    /// generation of the textures they view.
    slots: Vec<(u64, u32, u64)>,
}

static STATE: Mutex<Option<Textures>> = Mutex::new(None);

const FORMATS: [DXGI_FORMAT; 4] =
    [DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R16G16B16A16_FLOAT];

fn texture(device: &ID3D12Device, size: [u32; 2], format: DXGI_FORMAT) -> Option<ID3D12Resource> {
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(size[0]),
        Height: size[1],
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: a plain creation.
    unsafe {
        device
            .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, None, &mut made)
            .inspect_err(|e| tracing::warn!(error = %e, ?size, "dlss rr: a guide texture was not made"))
            .ok()?;
    }
    made
}

/// The first of the four slots of `heap` viewing our textures at `size` (made, or made again
/// for a new size).
fn slots(heap: &crate::descriptor::host::HostHeap, size: [u32; 2]) -> Option<u32> {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if state.as_ref().is_none_or(|t| t.size != size) {
        let device = &crate::host::host()?.device;
        let made: Vec<ID3D12Resource> = FORMATS.iter().filter_map(|&f| texture(device, size, f)).collect();
        let textures: [ID3D12Resource; 4] = made.try_into().ok()?;
        // The old ones go when the slots viewing them view others (or with their heap).
        let (generation, slots) = state.take().map_or((1, Vec::new()), |old| (old.generation + 1, old.slots));
        *state = Some(Textures { size, textures, generation, slots });
        tracing::info!(?size, "dlss rr: guide textures made");
    }
    let t = state.as_mut()?;
    let first = match t.slots.iter_mut().find(|(id, ..)| *id == heap.id()) {
        Some((_, first, made)) if *made == t.generation => return Some(*first),
        Some((_, first, made)) => {
            *made = t.generation;
            *first
        }
        None => {
            let first = heap.dynamic(4)?;
            t.slots.push((heap.id(), first, t.generation));
            first
        }
    };
    for (i, texture) in t.textures.iter().enumerate() {
        heap.texture_at(first + i as u32, texture, true);
    }
    Some(first)
}

fn uav_barrier() -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER { pResource: std::mem::ManuallyDrop::new(None) }),
        },
    }
}

/// What the guides' pass reads at the spatial filter: the G-buffer's colour, normal and
/// specular colour (shader views), the filter's output (unordered), the camera's rows.
pub(crate) struct Spatial {
    pub colour: D3D12_GPU_DESCRIPTOR_HANDLE,
    pub normal: D3D12_GPU_DESCRIPTOR_HANDLE,
    pub specular: D3D12_GPU_DESCRIPTOR_HANDLE,
    pub filtered: D3D12_GPU_DESCRIPTOR_HANDLE,
    pub cam: Range,
    /// The picture's size (the filter's output's).
    pub size: [u32; 2],
}

/// Records the guides' pass after the title's spatial filter. Whether it recorded: the list's
/// compute state is then ours.
pub(crate) fn after_spatial(list: &crate::host::HostList, heap: &crate::descriptor::host::HostHeap, at: &Spatial) -> bool {
    let Some(p) = pass() else { return false };
    if at.size.contains(&0) {
        return false;
    }
    let Some(first) = slots(heap, at.size) else { return false };
    let constants = [at.size[0], at.size[1], at.cam.len.min(u64::from(u32::MAX)) as u32];
    let l = &list.list;
    // SAFETY: an open list whose view heap is `heap` (the handles are in it); our textures and
    // the title's live while the list runs.
    unsafe {
        l.ResourceBarrier(&[uav_barrier()]);
        l.SetComputeRootSignature(&p.guides.0);
        l.SetPipelineState(&p.guides.1);
        l.SetComputeRootDescriptorTable(0, at.colour);
        l.SetComputeRootDescriptorTable(1, at.normal);
        l.SetComputeRootDescriptorTable(2, at.specular);
        l.SetComputeRootDescriptorTable(3, heap.gpu_handle(first));
        l.SetComputeRootDescriptorTable(4, at.filtered);
        l.SetComputeRootShaderResourceView(5, at.cam.gpu);
        l.SetComputeRoot32BitConstants(6, 3, constants.as_ptr().cast(), 0);
        l.Dispatch(at.size[0].div_ceil(8), at.size[1].div_ceil(8), 1);
        l.ResourceBarrier(&[uav_barrier()]);
    }
    GUIDES_AT.store(crate::queue::presented().max(1), Relaxed);
    static RAN: AtomicU64 = AtomicU64::new(0);
    let n = RAN.fetch_add(1, Relaxed);
    if n == 0 || n.is_power_of_two() {
        tracing::info!(times = n + 1, size = ?at.size, "dlss rr: guides written after the title's spatial filter");
    }
    true
}

/// Records the copy of the filters' output into the blur's (`blurred`, unordered, `size`) once
/// DLSS RR runs. Whether it recorded: the list's compute state is then ours.
pub(crate) fn after_blur(
    list: &crate::host::HostList,
    heap: &crate::descriptor::host::HostHeap,
    blurred: D3D12_GPU_DESCRIPTOR_HANDLE,
    size: [u32; 2],
) -> bool {
    if !(recent(RR_AT.load(Relaxed)) || noisy_always()) || !recent(GUIDES_AT.load(Relaxed)) || ab_off() {
        return false;
    }
    // `SIXMOON_AB=<s>,SIXMOON_DLSS_RR_FILTERS` (diagnostics): the title's filters' output and
    // the copy in turns.
    #[cfg(feature = "diagnostics")]
    if crate::ab::pick("SIXMOON_DLSS_RR_FILTERS") == Some(true) {
        return false;
    }
    // `SIXMOON_DLSS_RR_FILTERS=1`: the title's filtered reflections stay (DLSS RR still upscales).
    if keep_filters() {
        return false;
    }
    let Some(p) = pass() else { return false };
    let first = {
        let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let Some(t) = state.as_ref().filter(|t| t.size == size) else { return false };
        let Some(&(_, first, _)) = t.slots.iter().find(|(id, _, made)| *id == heap.id() && *made == t.generation) else {
            return false;
        };
        first
    };
    let constants = [size[0], size[1], u32::from(red())];
    let l = &list.list;
    // SAFETY: as in `after_spatial`.
    unsafe {
        l.ResourceBarrier(&[uav_barrier()]);
        l.SetComputeRootSignature(&p.blur.0);
        l.SetPipelineState(&p.blur.1);
        l.SetComputeRootDescriptorTable(0, heap.gpu_handle(first + 3));
        l.SetComputeRootDescriptorTable(1, blurred);
        l.SetComputeRoot32BitConstants(2, 3, constants.as_ptr().cast(), 0);
        l.Dispatch(size[0].div_ceil(8), size[1].div_ceil(8), 1);
        l.ResourceBarrier(&[uav_barrier()]);
    }
    static RAN: AtomicU64 = AtomicU64::new(0);
    let n = RAN.fetch_add(1, Relaxed);
    if n == 0 || n.is_power_of_two() {
        tracing::info!(times = n + 1, ?size, "dlss rr: the reflections before the title's temporal filter and blur go to the lighting");
    }
    true
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    #[test]
    fn the_passes_compile_where_dxc_is() {
        for entry in ["guides", "blur"] {
            match crate::hlsl::dxc_compile_for("dlss rr", super::SOURCE, entry, "cs_6_6") {
                Ok(code) => assert!(crate::hlsl::is_dxil(&code)),
                // No DXC on this machine (a bare runner): nothing to check.
                Err(e) => eprintln!("no DXC: {e}"),
            }
        }
    }
}
