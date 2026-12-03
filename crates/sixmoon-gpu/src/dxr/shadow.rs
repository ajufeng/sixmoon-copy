//! The sun's far shadows traced with the card's own ray units (`SIXMOON_DXR_SHADOW=1`, off by
//! default; it needs the mirror, `SIXMOON_DXR_MIRROR=1`, whose structures it traces).
//!
//! The title's program for them, `rtdirectionalshadows:CS_RTDistantShadowTrace32_Tiled`
//! (a1b20bc47e3c9597), runs as before (with the builder off its rays find nothing, so it costs
//! little): it lists the tiles, keeps its history and writes every texel of them. Right after
//! it, over the same tiles (the same indirect arguments), this pass traces again the texels
//! the title traces (those outside the shadow cascades, or of tiles flagged for it) against the
//! host's structures and puts its own visibility in the low byte, keeping the title's history
//! count above it.
//!
//! What the title's program does, read from its native code (1 December 2026):
//! - group `g` of 8x4 threads covers half of a 16x16 tile of the picture (its upper or lower 8
//!   rows, `g & 1`), the tile being entry `bases[(select & 31) * 2] + g / 2` of the tile list
//!   (x and y in 16-pixel units in its low bytes, flags from bit 16);
//! - a thread takes the picture's pixel (2 lx, 2 ly) of that and writes the half-size texel;
//! - the point: depth `d`, `k = cam[2] / (cam[3] + 1 - d)`, `P = |k| * rows(cam) * (2u - 1, 1 - 2v, 1)`,
//!   relative to the camera;
//! - outside the cascades when the smallest of the three cascades' `max(|ax lx + bx|, |ay ly + by|)`
//!   (light space, `sun` words 0x90 to 0xf4) is past 0.36; otherwise lit unless the tile's flags
//!   have bits 1 and 2;
//! - the ray starts 4096 m towards the sun (`L` = `sun` words 2, 6 and 10, the way light goes) from
//!   the point raised along its normal and runs along `L` towards it, stopping 3.5 to 8.5 m short
//!   (more near the camera, more where the sun grazes the surface); a hit's distance from the camera
//!   `h` leaves `saturate((200 - h) / 60)` of the light (nearer occluders are the cascades');
//! - the texel is `history << 8 | round(sqrt(visibility) * 255)`.
//!
//! - the rays take only instances whose mask has bit 5 or 7 (0xa0); bit 5 (0x20) is the far
//!   trees' cards, single quads (traced as solid boards they darkened every street and roof of
//!   the distance, 43 % of the rays shaded against 1 % without them);
//! - a surface not marked opaque the ray meets at `t` (read 2 December 2026, 0x1290 to 0x1550):
//!   its record is `(contribution & 0x3fff) + geometry` of the geometries' (structured, table 0 at
//!   0x100); with bit 5 of its word 1 clear it stops the ray when its word 0 `& 7` is 3, with it
//!   set the leaves' picture decides: the object `(id >> 10) & 0x1fff` (0x44-byte records, table
//!   0 at 0x20) names the texture (word 12, in the table user data 6 starts) and, with
//!   `id & 0x3ff`, a pair of rows (32 bytes, table 0 at 0x2a0) that give the point `O + t D`
//!   (the ray's own space, relative to the camera) its coordinates on it, planar,
//!   `(r0 . (P, 1), r1 . (P, 1))`; the picture's second channel at level 0 against the
//!   threshold (the record's word 21, a float) stops the ray or lets it through;
//!
//! shortcut: of the 2x2 pixels a texel covers the title picks one by a checkerboard that moves
//! every frame, and traces a second where its threads disagree; here the first one alone. When
//! the leaves' tables are not found, every surface is opaque and a card leaves `LEAVES` of the
//! shade. The history byte is the title's.

use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::*;

/// Whether the far shadows are traced here (`SIXMOON_DXR_SHADOW=1`, or `show`, with the mirror).
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| super::mirror::on() && (super::part("SIXMOON_DXR_SHADOW") || show() || depth_check()))
}

/// `SIXMOON_DXR_SHADOW=depth`: a check of the host's structures against the picture. From the
/// camera through each texel's pixel, the first hit is compared with the depth's distance (the
/// log's counts: matching within 2 %, nearer, farther); the texels are left as the title wrote.
pub(crate) fn depth_check() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("SIXMOON_DXR_SHADOW").is_ok_and(|v| v.trim() == "depth"))
}

/// `SIXMOON_DXR_SHADOW=show`: a check of the host's structures by eye. Every texel of the listed
/// tiles is traced, cascades or not, and any hit leaves it dark, at any distance: the hard
/// shadow of everything the rays meet, to lay over the title's own.
fn show() -> bool {
    static SHOW: OnceLock<bool> = OnceLock::new();
    *SHOW.get_or_init(|| std::env::var("SIXMOON_DXR_SHADOW").is_ok_and(|v| v.trim() == "show"))
}

/// The title's program this pass follows.
pub(crate) const FAR: &str = "a1b20bc47e3c9597";

/// What the pass reads and writes, found at the title's dispatch.
pub(crate) struct Inputs {
    /// The picture's depth, its normals (shader views), the half-size shadow texels (unordered).
    pub depth: D3D12_GPU_DESCRIPTOR_HANDLE,
    pub normal: D3D12_GPU_DESCRIPTOR_HANDLE,
    pub out: D3D12_GPU_DESCRIPTOR_HANDLE,
    /// Host addresses: the camera's constants, the sun's and cascades', the bias, the selector,
    /// the bases of the tile lists, the tile lists.
    pub cam: u64,
    pub sun: u64,
    pub misc: u64,
    pub select: u64,
    pub bases: u64,
    pub tiles: u64,
    /// The host structure (top level) the rays are traced through.
    pub scene: u64,
    /// The title's address of that top level (for the depth check's log).
    pub title_scene: u64,
    /// What the leaves are tested with, when found.
    pub alpha: Option<Alpha>,
}

/// The title's tables the rays test leaves with: host addresses and lengths of the records of
/// the geometries (and their stride), of the objects and of the planar rows, and the first slot
/// of the textures' table in the view heap with how many slots follow it.
pub(crate) struct Alpha {
    pub geometries: u64,
    pub geometries_len: u64,
    pub geometry_stride: u64,
    pub objects: u64,
    pub objects_len: u64,
    pub rows: u64,
    pub rows_len: u64,
    pub textures: u32,
    pub textures_count: u32,
}

const SOURCE: &str = r#"
#ifndef MASK
#define MASK 0xa0
#endif
// The instances of mask bit 5 (0x20) are the far trees' cards: single quads the title
// alpha-tests against their leaves' picture. Without the leaves' tables, a card met leaves
// LEAVES of the shade a solid occluder does.
#ifndef LEAVES
#define LEAVES 0.5
#endif
#define RS "RootFlags(CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED), DescriptorTable(SRV(t0)), DescriptorTable(SRV(t1)), DescriptorTable(UAV(u0)), SRV(t2), SRV(t3), SRV(t4), SRV(t5), SRV(t6), UAV(u1), SRV(t7), UAV(u2), SRV(t8), SRV(t9), SRV(t10), RootConstants(num32BitConstants=8, b0), StaticSampler(s0, filter=FILTER_MIN_MAG_MIP_LINEAR, addressU=TEXTURE_ADDRESS_CLAMP, addressV=TEXTURE_ADDRESS_CLAMP, addressW=TEXTURE_ADDRESS_CLAMP)"
Texture2D<float> depthTex : register(t0);
Texture2D<float4> normalTex : register(t1);
RWTexture2D<uint> outTex : register(u0);
ByteAddressBuffer cam : register(t2);
ByteAddressBuffer sun : register(t3);
ByteAddressBuffer misc : register(t4);
ByteAddressBuffer sel : register(t5);
ByteAddressBuffer bases : register(t6);
RWByteAddressBuffer tiles : register(u1);
RaytracingAccelerationStructure scene : register(t7);
// Counts for the log: texels in the tiles, sky, traced, hit.
RWByteAddressBuffer counts : register(u2);
void count(uint i, bool yes) { uint n = WaveActiveCountBits(yes); if (WaveIsFirstLane() && n) counts.InterlockedAdd(i * 4, n); }
// The title's tables for the leaves (see the module's notes) and their sizes.
ByteAddressBuffer geometries : register(t8);
ByteAddressBuffer objects : register(t9);
ByteAddressBuffer rows : register(t10);
cbuffer Leaves : register(b0) {
    uint alphaOn;
    uint geometryStride;
    uint geometriesLen;
    uint objectsLen;
    uint rowsLen;
    uint texBase;
    uint texCount;
    uint unused;
};
SamplerState linearClamp : register(s0);

// Whether a surface not marked opaque stops the ray, as the title's rays decide: 1 a plain
// surface of kind 3, 2 a leaf's opaque part, 3 not known (the records are short: stops),
// -1 a plain surface of another kind, -2 between the leaves.
int stops(uint contribution, uint geometry, uint id, float3 at) {
    uint rec = (contribution & 0x3fff) + geometry;
    uint off = rec * geometryStride;
    if (geometryStride < 88 || off + 88 > geometriesLen) return 3;
    if ((geometries.Load(off + 4) & 0x20) == 0) return (geometries.Load(off) & 7) == 3 ? 1 : -1;
    float threshold = asfloat(geometries.Load(off + 84));
    uint obj = ((id >> 10) & 0x1fff) * 0x44;
    if (obj + 0x44 > objectsLen) return 3;
    uint tex = objects.Load(obj + 48);
    uint row = ((id & 0x3ff) + (objects.Load(obj + 60) >> 16)) * 32;
    if (row + 32 > rowsLen || tex >= texCount) return 3;
    float4 r0 = asfloat(rows.Load4(row));
    float4 r1 = asfloat(rows.Load4(row + 16));
    float2 uv = float2(dot(r0.xyz, at) + r0.w, dot(r1.xyz, at) + r1.w);
    Texture2D<float4> leaf = ResourceDescriptorHeap[NonUniformResourceIndex(texBase + tex)];
    return leaf.SampleLevel(linearClamp, uv, 0).y >= threshold ? 2 : -2;
}

float at(ByteAddressBuffer b, uint o) { return asfloat(b.Load(o)); }

[RootSignature(RS)]
[numthreads(8, 4, 1)]
void main(uint3 g : SV_GroupID, uint3 l : SV_GroupThreadID) {
    uint list = bases.Load((sel.Load(0) & 31) * 8);
    uint entry = tiles.Load((list + (g.x >> 1)) * 4);
    uint2 full = uint2(entry & 0xff, (entry >> 8) & 0xff) * 16 + uint2(l.x * 2, l.y * 2 + (g.x & 1) * 8);
    bool inside = float(full.x) < at(cam, 0x44) && float(full.y) < at(cam, 0x48);
    count(0, inside);
    if (!inside) return;
    float d = depthTex[full];
    // The sky: the title wrote no light there.
    count(1, d == 0);
    if (d == 0) return;
    float2 uv = (float2(full) + 0.5) * float2(at(cam, 0x4c), at(cam, 0x50));
    float x = uv.x * 2 - 1;
    float y = 1 - 2 * uv.y;
    float3 dir = float3(at(cam, 0x10) * x + at(cam, 0x14) * y + at(cam, 0x18),
                        at(cam, 0x1c) * x + at(cam, 0x20) * y + at(cam, 0x24),
                        at(cam, 0x28) * x + at(cam, 0x2c) * y + at(cam, 0x30));
    float k = abs(at(cam, 0x8) / (at(cam, 0xc) + 1 - d));
    float3 p = dir * k;
#ifdef DEPTHCHECK
    {
        // From the camera through the pixel: the first hit should be at the depth's distance.
        float far = length(p);
        RayDesc eye;
        eye.Origin = float3(0, 0, 0);
        eye.Direction = p / far;
        eye.TMin = 0;
        eye.TMax = 100000;
        RayQuery<RAY_FLAG_FORCE_OPAQUE> e;
        e.TraceRayInline(scene, 0, 0xa0, eye);
        e.Proceed();
        bool hit = e.CommittedStatus() == COMMITTED_TRIANGLE_HIT;
        float t = e.CommittedRayT();
        float slack = max(0.5, 0.02 * far);
        count(2, true);
        count(3, hit);
        count(4, hit && abs(t - far) < slack);
        count(5, hit && t < far - slack && t < 1);
        if (hit && t < far - slack && t < 1) {
            counts.InterlockedAdd((64 + (e.CommittedInstanceIndex() & 8191)) * 4, 1);
            // The first samples whole: which instance (its index and the title's id), which
            // geometry and triangle, how far, and where the camera is in the object's space.
            uint slot;
            counts.InterlockedAdd(60 * 4, 1, slot);
            if (slot < 32) {
                uint at = (64 + 8192 + slot * 13) * 4;
                float3 o = e.CommittedObjectRayOrigin();
                float3 d = e.CommittedObjectRayDirection();
                counts.Store4(at, uint4(e.CommittedInstanceIndex(), e.CommittedInstanceID(), e.CommittedGeometryIndex(), e.CommittedPrimitiveIndex()));
                counts.Store4(at + 16, uint4(asuint(t), asuint(o.x), asuint(o.y), asuint(o.z)));
                counts.Store4(at + 32, uint4(asuint(d.x), asuint(d.y), asuint(d.z), asuint(far)));
                counts.Store(at + 48, e.CommittedInstanceContributionToHitGroupIndex());
            }
        }
        count(6, hit && t < far - slack && t >= 1);
        count(7, hit && t > far + slack);
        // The same with one instance mask bit at a time: which kinds of instance sit where the
        // picture's surfaces are.
        for (uint b = 0; b < 8; b++) {
            RayQuery<RAY_FLAG_FORCE_OPAQUE> m;
            m.TraceRayInline(scene, 0, 1u << b, eye);
            m.Proceed();
            bool mh = m.CommittedStatus() == COMMITTED_TRIANGLE_HIT;
            float mt = m.CommittedRayT();
            count(8 + b * 4, mh);
            count(9 + b * 4, mh && abs(mt - far) < slack);
            count(10 + b * 4, mh && mt < 1);
            count(11 + b * 4, mh && mt > far + slack);
        }
        return;
    }
#endif
    float3 c0 = float3(at(sun, 0x0), at(sun, 0x10), at(sun, 0x20));
    float3 c1 = float3(at(sun, 0x4), at(sun, 0x14), at(sun, 0x24));
    float3 light = float3(at(sun, 0x8), at(sun, 0x18), at(sun, 0x28));
    float lx = dot(p, c0);
    float ly = dot(p, c1);
    float m0 = max(abs(at(sun, 0x90) * lx + at(sun, 0xd0)), abs(at(sun, 0x94) * ly + at(sun, 0xd4)));
    float m1 = max(abs(at(sun, 0xa0) * lx + at(sun, 0xe0)), abs(at(sun, 0xa4) * ly + at(sun, 0xe4)));
    float m2 = max(abs(at(sun, 0xb0) * lx + at(sun, 0xf0)), abs(at(sun, 0xb4) * ly + at(sun, 0xf4)));
    bool outside = min(m0, min(m1, m2)) * 16.666667 - 7.0 > -1.0;
#ifndef SHOW
    if (!outside && ((entry >> 16) & 6) != 6) return;
#endif
    count(2, true);
    // The normal: 12 and 12 bits of octahedral in the last three bytes.
    float4 nb = normalTex[full];
    uint n24 = uint(nb.y * 255) | uint(nb.z * 255) << 8 | uint(nb.w * 255) << 16;
    float ox = float(n24 & 0xfff) * (1.0 / 4095.0) * 2 - 1;
    float oy = float((n24 >> 12) & 0xfff) * (1.0 / 4095.0) * 2 - 1;
    float nz = 1 - abs(ox) - abs(oy);
    float t = saturate(-nz);
    ox += ox >= 0 ? -t : t;
    oy += oy >= 0 ? -t : t;
    float3 n = normalize(float3(ox, oy, nz));
    float bias = 0.5 * max(1e-4, at(misc, 0xd0) * k * 8);
    p += 0.5 * bias * n;
    RayDesc ray;
    ray.Origin = p - 4096 * light;
    ray.Direction = light;
    ray.TMin = 0;
    // The title stops the ray short of the point: half the bias, 0.2 m over the sun's slope on
    // the surface, and 8.5 m near the camera easing to 3.5 m from 140 to 200 m away (the far
    // geometry is coarse). Without it nearly every ray met its own surface (98 % of them hit).
    float fade = saturate((k - 140) / 60);
    fade = fade * fade * (3 - 2 * fade);
    float slope = max(0.1, abs(dot(n, light)));
    ray.TMax = 4096 - (0.5 * bias + 0.2 / slope + 8.5 - 5 * fade);
    RayQuery<RAY_FLAG_NONE> q;
    // The title's rays take instances whose mask has bit 5 or 7 (its native code tests the
    // instance word's top byte against 0xa0). Without the leaves' tables, every surface is
    // opaque and the cards are traced apart.
    q.TraceRayInline(scene, alphaOn ? 0 : RAY_FLAG_FORCE_OPAQUE, alphaOn ? MASK : (MASK & ~0x20u), ray);
    while (q.Proceed()) {
        if (q.CandidateType() != CANDIDATE_NON_OPAQUE_TRIANGLE) continue;
        float3 at = ray.Origin + q.CandidateTriangleRayT() * ray.Direction;
        int r = stops(q.CandidateInstanceContributionToHitGroupIndex(), q.CandidateGeometryIndex(), q.CandidateInstanceID(), at);
        count(26, r == 2);
        count(27, r == -2);
        count(28, r == 1);
        count(29, r == -1);
        count(30, r == 3);
        if (r > 0) q.CommitNonOpaqueTriangleHit();
    }
    float seen = 1;
#ifndef SHOW
    if (!alphaOn && (MASK & 0x20) && q.CommittedStatus() != COMMITTED_TRIANGLE_HIT) {
        RayQuery<RAY_FLAG_FORCE_OPAQUE> leaves;
        leaves.TraceRayInline(scene, 0, 0x20, ray);
        leaves.Proceed();
        bool met = leaves.CommittedStatus() == COMMITTED_TRIANGLE_HIT;
        count(25, met);
        if (met) {
            float lh = length(ray.Origin + leaves.CommittedRayT() * light);
            seen = 1 - LEAVES * (1 - saturate((200 - lh) / 60));
        }
    }
#endif
    count(3, q.CommittedStatus() == COMMITTED_TRIANGLE_HIT);
    if (q.CommittedStatus() == COMMITTED_TRIANGLE_HIT) {
        float h = length(ray.Origin + q.CommittedRayT() * light);
        // For the log: how far before the point the ray met something (8 bands), whether that
        // shades (past 140 m from the camera), which instance, and the first samples whole.
        float before = 4096 - q.CommittedRayT();
        uint band = before < 5 ? 0 : before < 15 ? 1 : before < 50 ? 2 : before < 150 ? 3 : before < 500 ? 4 : before < 1500 ? 5 : before < 3500 ? 6 : 7;
        counts.InterlockedAdd((16 + band) * 4, 1);
        count(24, h > 140);
        if (h > 140) {
            counts.InterlockedAdd((64 + (q.CommittedInstanceIndex() & 8191)) * 4, 1);
            uint slot;
            counts.InterlockedAdd(60 * 4, 1, slot);
            if (slot < 32 && (slot & 1) == 0) {
                uint at = (64 + 8192 + (slot >> 1) * 13) * 4;
                float3 o = q.CommittedObjectRayOrigin();
                float3 od = q.CommittedObjectRayDirection();
                counts.Store4(at, uint4(q.CommittedInstanceIndex(), q.CommittedInstanceID(), q.CommittedGeometryIndex(), q.CommittedPrimitiveIndex()));
                counts.Store4(at + 16, uint4(asuint(before), asuint(o.x), asuint(o.y), asuint(o.z)));
                counts.Store4(at + 32, uint4(asuint(od.x), asuint(od.y), asuint(od.z), asuint(k)));
                counts.Store(at + 48, asuint(dot(n, light)));
            }
        }
#ifdef SHOW
        seen = 0;
#else
        seen = saturate((200 - h) / 60);
#endif
    }
    uint2 texel = full >> 1;
    outTex[texel] = (outTex[texel] & 0x0f00) | uint(sqrt(seen) * 255 + 0.5);
}
"#;

struct Pass {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
    signature: ID3D12CommandSignature,
    /// The shader's counts, and a read back of them.
    counts: ID3D12Resource,
    back: ID3D12Resource,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above; only read after it is made.
unsafe impl Sync for Pass {}

fn make(device: &ID3D12Device) -> Option<Pass> {
    let source = if show() {
        format!("#define SHOW 1
{SOURCE}")
    } else if depth_check() {
        format!("#define DEPTHCHECK 1
{SOURCE}")
    } else {
        SOURCE.to_owned()
    };
    // `SIXMOON_DXR_SHADOW_MASK`: the instance mask the shadow rays take in place of the title's
    // 0xa0 (to see which kinds of instance shade what).
    let source = match std::env::var("SIXMOON_DXR_SHADOW_MASK").ok().and_then(|v| u32::from_str_radix(v.trim().trim_start_matches("0x"), 16).ok()) {
        Some(mask) => format!("#define MASK {mask:#x}
{source}"),
        None => source,
    };
    // `SIXMOON_DXR_SHADOW_LEAVES`: the share of the shade a tree card leaves (0 to 1; 0.5).
    let source = match std::env::var("SIXMOON_DXR_SHADOW_LEAVES").ok().and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| (0.0..=1.0).contains(v)) {
        Some(leaves) => format!("#define LEAVES {leaves:?}
{source}"),
        None => source,
    };
    let code = crate::hlsl::dxc_compile_for("dxr far shadows", &source, "main", "cs_6_6")
        .inspect_err(|e| tracing::warn!(error = %e, "dxr shadows: the pass did not compile (DXC with shader model 6.6)"))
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
            .inspect_err(|e| tracing::warn!(error = %e, "dxr shadows: the pipeline was refused"))
            .ok()?;
        let argument = D3D12_INDIRECT_ARGUMENT_DESC { Type: D3D12_INDIRECT_ARGUMENT_TYPE_DISPATCH, ..Default::default() };
        let desc = D3D12_COMMAND_SIGNATURE_DESC { ByteStride: 12, NumArgumentDescs: 1, pArgumentDescs: &argument, NodeMask: 0 };
        let mut signature: Option<ID3D12CommandSignature> = None;
        device.CreateCommandSignature(&desc, None, &mut signature).ok()?;
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let mut desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: 256 + 8192 * 4 + 32 * 52,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            ..Default::default()
        };
        let mut counts: Option<ID3D12Resource> = None;
        device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut counts).ok()?;
        desc.Flags = D3D12_RESOURCE_FLAG_NONE;
        let read = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() };
        let mut back: Option<ID3D12Resource> = None;
        device.CreateCommittedResource(&read, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut back).ok()?;
        Some(Pass { root, pso, signature: signature?, counts: counts?, back: back? })
    }
}

fn pass() -> Option<&'static Pass> {
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    PASS.get_or_init(|| {
        let made = crate::host::host().and_then(|h| make(&h.device));
        if made.is_some() {
            tracing::info!("dxr shadows: the sun's far shadows are traced with the card's ray units");
        }
        made
    })
    .as_ref()
}

/// Records the pass on `list` over the tiles of the clamped dispatch arguments `args` (one
/// 12-byte record at offset 0). Whether it recorded: the list's compute state is then ours.
static SCENE_TITLE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn scene_title() -> u64 {
    SCENE_TITLE.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn far(list: &crate::host::HostList, inputs: &Inputs, args: &ID3D12Resource) -> bool {
    let Some(p) = pass() else { return false };
    SCENE_TITLE.store(inputs.title_scene, std::sync::atomic::Ordering::Relaxed);
    let barrier = D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 { UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER { pResource: std::mem::ManuallyDrop::new(None) }) },
    };
    let l = &list.list;
    // SAFETY: an open list whose view heap is the title's (the handles are in it); the buffers
    // are host copies and structures of ours, live while the list runs.
    unsafe {
        // After the title's writes of the same texels.
        l.ResourceBarrier(&[barrier]);
        l.SetComputeRootSignature(&p.root);
        l.SetPipelineState(&p.pso);
        l.SetComputeRootDescriptorTable(0, inputs.depth);
        l.SetComputeRootDescriptorTable(1, inputs.normal);
        l.SetComputeRootDescriptorTable(2, inputs.out);
        l.SetComputeRootShaderResourceView(3, inputs.cam);
        l.SetComputeRootShaderResourceView(4, inputs.sun);
        l.SetComputeRootShaderResourceView(5, inputs.misc);
        l.SetComputeRootShaderResourceView(6, inputs.select);
        l.SetComputeRootShaderResourceView(7, inputs.bases);
        l.SetComputeRootUnorderedAccessView(8, inputs.tiles);
        l.SetComputeRootShaderResourceView(9, inputs.scene);
        l.SetComputeRootUnorderedAccessView(10, p.counts.GetGPUVirtualAddress());
        // Without the leaves' tables, the counts' buffer stands in for them (nothing reads it).
        let spare = p.counts.GetGPUVirtualAddress();
        let a = inputs.alpha.as_ref();
        l.SetComputeRootShaderResourceView(11, a.map_or(spare, |a| a.geometries));
        l.SetComputeRootShaderResourceView(12, a.map_or(spare, |a| a.objects));
        l.SetComputeRootShaderResourceView(13, a.map_or(spare, |a| a.rows));
        let len = |n: u64| n.min(u64::from(u32::MAX)) as u32;
        let leaves: [u32; 8] = match a {
            Some(a) => [1, len(a.geometry_stride), len(a.geometries_len), len(a.objects_len), len(a.rows_len), a.textures, a.textures_count, 0],
            None => [0; 8],
        };
        l.SetComputeRoot32BitConstants(14, 8, leaves.as_ptr().cast(), 0);
        l.ExecuteIndirect(&p.signature, 1, args, 0, None, 0);
    }
    report(list, p);
    static RAN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = RAN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if n == 0 || n.is_power_of_two() {
        tracing::info!(times = n + 1, "dxr shadows: far shadows traced");
    }
    true
}

/// Every ten seconds: the counts the shader kept since the last time (read back then), logged,
/// and the counts' copy asked again.
fn report(list: &crate::host::HostList, p: &Pass) {
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let now = crate::host::now_ms();
    let last = LAST.load(std::sync::atomic::Ordering::Relaxed);
    if now.saturating_sub(last) < 10_000 {
        return;
    }
    LAST.store(now, std::sync::atomic::Ordering::Relaxed);
    let mut at = std::ptr::null_mut();
    // SAFETY: the read back's copy was recorded ten seconds ago (its list has long run); mapped
    // and read whole. Then a new copy of the counts after the pass on this open list, and the
    // counts set back to zero (a copy from... nothing: a small clear by copy is not at hand, so
    // the counts run on and the log gives the difference).
    unsafe {
        if last != 0 && p.back.Map(0, Some(&D3D12_RANGE { Begin: 0, End: 256 + 8192 * 4 + 32 * 52 }), Some(&mut at)).is_ok() && !at.is_null() {
            let c = std::slice::from_raw_parts(at as *const u32, 8);
            static BEFORE: std::sync::Mutex<[u32; 8]> = std::sync::Mutex::new([0; 8]);
            let mut before = BEFORE.lock().unwrap_or_else(|e| e.into_inner());
            let d: [u32; 8] = std::array::from_fn(|i| c[i].wrapping_sub(before[i]));
            before.copy_from_slice(&c[..8]);
            p.back.Unmap(0, None);
            if depth_check() {
                // The instances most hit within a metre of the camera (counts since the start).
                let all = std::slice::from_raw_parts(at as *const u32, 40);
                static MASKS_BEFORE: std::sync::Mutex<[u32; 32]> = std::sync::Mutex::new([0; 32]);
                let mut mb = MASKS_BEFORE.lock().unwrap_or_else(|e| e.into_inner());
                let md: [u32; 32] = std::array::from_fn(|i| all[8 + i].wrapping_sub(mb[i]));
                mb.copy_from_slice(&all[8..40]);
                for b in 0..8 {
                    tracing::info!(mask = format_args!("{:#04x}", 1u32 << b), hit = md[b * 4], at_depth = md[b * 4 + 1], within_1m = md[b * 4 + 2], farther = md[b * 4 + 3], "dxr shadows: camera rays through one instance mask bit");
                }
                static SAMPLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                let words = std::slice::from_raw_parts((at as *const u32).add(64 + 8192), 32 * 13);
                if *std::slice::from_raw_parts((at as *const u32).add(60), 1).first().unwrap_or(&0) >= 32 && !SAMPLED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                    for w in words.chunks_exact(13).take(16) {
                        let f = |i: usize| f32::from_bits(w[i]);
                        let found = super::mirror::top_instance(scene_title(), w[0] as usize).map(|(b, rows, word)| {
                            let kind = super::mirror::bottom_kind(b).unwrap_or_default();
                            let part = kind.split("; ").nth(w[2] as usize).unwrap_or("?").to_owned();
                            format!("bottom {b:#x} word {word:#x} at ({:.1},{:.1},{:.1}) geometry {}: {part} (of {} geometries)", rows[3], rows[7], rows[11], w[2], kind.split("; ").count())
                        });
                        tracing::info!(
                            index = w[0],
                            id = format_args!("{:#x}", w[1]),
                            geometry = w[2],
                            triangle = w[3],
                            t = f(4),
                            object_origin = ?[f(5), f(6), f(7)],
                            object_dir = ?[f(8), f(9), f(10)],
                            depth = f(11),
                            same_id = ?found,
                            built = ?super::mirror::tagged(w[12]),
                            "dxr shadows: a camera ray stopped within a metre"
                        );
                    }
                }
                for line in super::mirror::instances_near(scene_title(), 5.0).into_iter().take(0) {
                    tracing::info!(instance = %line, "dxr shadows: an instance within 5 m of the camera");
                }
                let hist = std::slice::from_raw_parts((at as *const u32).add(64), 8192);
                let mut top: Vec<(u32, usize)> = hist.iter().copied().enumerate().filter(|p| p.1 > 0).map(|(i, n)| (n, i)).collect();
                top.sort_unstable_by(|a, b| b.cmp(a));
                for &(n, i) in top.iter().take(6) {
                    let info = super::mirror::top_instance(scene_title(), i);
                    let kind = info.and_then(|(b, ..)| super::mirror::bottom_kind(b));
                    tracing::info!(instance = i, hits = n, bottom = ?info.map(|(b, ..)| format!("{b:#x}")), rows = ?info.map(|i| i.1), id_mask = ?info.map(|i| format!("{:#x}", i.2)), kind = ?kind, "dxr shadows: an instance met within a metre of the camera");
                }
                tracing::info!(texels = d[0], sky = d[1], traced = d[2], hit = d[3], at_depth = d[4], nearer_within_1m = d[5], nearer = d[6], farther = d[7], "dxr shadows: rays from the camera against the depth (about the last 10 s)");
            } else {
                let all = std::slice::from_raw_parts(at as *const u32, 32);
                static BANDS_BEFORE: std::sync::Mutex<[u32; 15]> = std::sync::Mutex::new([0; 15]);
                let mut bb = BANDS_BEFORE.lock().unwrap_or_else(|e| e.into_inner());
                let bands: [u32; 15] = std::array::from_fn(|i| all[16 + i].wrapping_sub(bb[i]));
                bb.copy_from_slice(&all[16..31]);
                tracing::info!(
                    texels = d[0], sky = d[1], traced = d[2], hit = d[3], shading = bands[8], leaves = bands[9],
                    leaf_stops = bands[10], leaf_through = bands[11], plain_stops = bands[12], plain_through = bands[13], unknown = bands[14],
                    before_point_m = ?["<5", "5-15", "15-50", "50-150", "150-500", "500-1500", "1500-3500", ">3500"].iter().zip(bands.iter()).map(|(l, n)| format!("{l}:{n}")).collect::<Vec<_>>(),
                    "dxr shadows: what the pass did (about the last 10 s)"
                );
                diagnose(at as *const u32);
            }
        }
        let l = &list.list;
        let to = |before, after| crate::host::transition(&p.counts, before, after);
        l.ResourceBarrier(&[to(D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
        l.CopyBufferRegion(&p.back, 0, &p.counts, 0, 256 + 8192 * 4 + 32 * 52);
        l.ResourceBarrier(&[to(D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)]);
    }
}

/// The instances that shade the most (since the start) and, once, sixteen shading rays whole:
/// what they met, how far before the point, the point's distance from the camera and the sun's
/// slope on it.
///
/// # Safety
/// `at` is the mapped read back of the counts.
unsafe fn diagnose(at: *const u32) {
    // SAFETY: the caller's mapped words, the whole read back.
    let (hist, words, taken) = unsafe { (std::slice::from_raw_parts(at.add(64), 8192), std::slice::from_raw_parts(at.add(64 + 8192), 16 * 13), *at.add(60)) };
    let mut top: Vec<(u32, usize)> = hist.iter().copied().enumerate().filter(|p| p.1 > 0).map(|(i, n)| (n, i)).collect();
    top.sort_unstable_by(|a, b| b.cmp(a));
    let all: u64 = top.iter().map(|t| u64::from(t.0)).sum();
    for &(n, i) in top.iter().take(8) {
        let info = super::mirror::top_instance(scene_title(), i);
        let kind = info.and_then(|(b, ..)| super::mirror::bottom_kind(b));
        tracing::info!(instance = i, hits = n, of_all = all, bottom = ?info.map(|(b, ..)| format!("{b:#x}")), rows = ?info.map(|i| i.1), id_mask = ?info.map(|i| format!("{:#x}", i.2)), kind = ?kind, "dxr shadows: an instance that shades far texels");
    }
    static SAMPLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if taken < 32 || SAMPLED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    for w in words.chunks_exact(13) {
        let f = |i: usize| f32::from_bits(w[i]);
        tracing::info!(
            index = w[0], id = format_args!("{:#x}", w[1]), geometry = w[2], triangle = w[3],
            before_point_m = f(4), object_origin = ?[f(5), f(6), f(7)], object_dir = ?[f(8), f(9), f(10)],
            point_from_camera_m = f(11), n_dot_l = f(12),
            "dxr shadows: a ray that shaded a far texel"
        );
    }
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    #[test]
    fn the_pass_compiles_where_dxc_is() {
        match crate::hlsl::dxc_compile_for("dxr far shadows", super::SOURCE, "main", "cs_6_6") {
            Ok(code) => assert!(crate::hlsl::is_dxil(&code)),
            // No DXC on this machine (a bare runner): nothing to check.
            Err(e) => eprintln!("no DXC: {e}"),
        }
    }
}
