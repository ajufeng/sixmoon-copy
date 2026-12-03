//! The indirect light's rays traced with the card's own ray units (`SIXMOON_DXR_PROBES=1`, or
//! `SIXMOON_DXR=1` with the rest of the ray tracing; it needs the mirror, `SIXMOON_DXR_MIRROR`,
//! whose structures it traces).
//!
//! The title lights what the sun and lamps do not reach directly from rays shot out of probes
//! spread over the picture: `indirect_diffuse_lighting:CS_ScreenProbes_TraceRays_RayBinning_BVH_
//! Mixed_ShaderBinning_WithFar` (f22a76fcb967ee59). As with the reflections
//! (`crate::dxr::reflect`), with the console's builder off its rays find nothing and it writes
//! every ray as a miss, counted into the miss's shading bin; right after it this pass traces the
//! same rays again against the host's structures and, where one hits, writes the record the
//! title's program would have written, so that the title's own programs after it (the shading
//! bins, the probes' filters, the irradiance cache) light the hit as on the console.
//!
//! What the title's program does, read from its native code (2 December 2026; `t0` and `t1` its
//! tables 0 and 1, byte offsets):
//! - group `g` is a bin: its header (`t1` 0x40, typed `u32`) gives a count (`>> 27`, 0 meaning
//!   32) and the offset (`& 0x7ffffff`) of its rays in the list (`t1` 0x00): the probe in the low
//!   16 bits, the ray (0 to 127) in the high 16; the ray's number `i = probe * 128 + ray`;
//! - the probe (`t1` 0xe0, three words): its pixel (13 and 13 bits of word 0), its flags (word 0
//!   `>> 26`), its linear depth (word 1, negative: no probe) and a kind (word 2 `& 0x07000000`);
//!   the ray word (`t0` 0xe0, typed `u32`, above 0x3fffffff: no ray) the direction, 13 and 13
//!   bits of concentric octahedral;
//! - the point `P = rows(cam) * (2u - 1, 1 - 2v, 1) * depth` (camera constants `t1` 0xa0, as the
//!   reflections'); moved along the ray by `min(lerp(k[0x110], k[0x114], saturate(d k[0x118] +
//!   k[0x11c])), d)` (`d` the ray's distance, `t1` 0x80, 16-bit) for probes of kind 3 without flag 4, by
//!   0.08 (kind 3) or 0.02 for rays past 0x77 of probes with flag 1, else pulled towards the
//!   camera by `k[0x64]` (`k` the constants at `t1` 0x1c0);
//! - the length: `k[0xa4]`, or inside one of the cascades of the placed constants (`t0` 0x380:
//!   centres and scales from 0x4b0 and 0x50c, 16 bytes apart, their number at 0x72c) for probes
//!   with flag 8, `3.4641 k[0xa0] c[0x41c + 16 n] / c[0x408]`; a negative one is 10 km;
//! - the top levels `A` (`t1` 0x20) and `B` (`t1` 0x60) walked as the reflections', instance
//!   mask 0xda; a candidate's geometry record (`t0` 0x260, word 0 of `contribution + geometry`)
//!   skips it with any of bits 11, 12 and 14 to 17, or (transparent, the nearest noted) with
//!   bit 9; word 0 from 0xffc00000 is no record. No alpha test;
//! - every ray's record at `3 i` of `t1` 0x160, three words as the reflections' (the first word's
//!   bit 15 and the second's bits 10 to 16 from a far walk, 0 here), word `i` of `t1` 0x180, the
//!   bin at `i` of `t1` 0x140 (16-bit; `(contribution + geometry) & 0x3fff`, a miss `k[0x4c]`, 0xffff no
//!   ray) and counted at `t1` 0x100.
//!
//! shortcut: the third top level (`t1` 0xc0, the far one, walked after a miss) is not walked;
//! the irradiance cache's cells the program marks around a hit (`t1` 0x120, `t0` 0xec0) are not
//! marked.

use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::*;

pub(crate) use super::reflect::Range;

/// Whether the indirect light's rays are traced here (`SIXMOON_DXR_PROBES=1`, with the mirror).
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| super::mirror::on() && super::part("SIXMOON_DXR_PROBES"))
}

/// The title's program this pass follows.
pub(crate) const RAYS: &str = "f22a76fcb967ee59";

/// A buffer the pass reads or writes, with the bytes from one of its elements to the next.
#[derive(Clone, Copy)]
pub(crate) struct Strided {
    pub range: Range,
    pub stride: u64,
}

/// What the pass reads and writes, found at the title's dispatch.
pub(crate) struct Inputs {
    /// Read: the bins' headers, the ray list, the probes, the ray words, the rays' distances.
    pub headers: Strided,
    pub list: Strided,
    pub probes: Strided,
    pub words: Strided,
    pub distances: Strided,
    /// Read: the camera's constants, the tracing constants, the placed constants, the geometry
    /// records.
    pub cam: Range,
    pub constants: Range,
    pub placed: Range,
    pub geometries: Strided,
    /// The host top levels `A` and (when built) `B`, with the title's place of each host
    /// instance.
    pub scene_a: (u64, Range),
    pub scene_b: Option<(u64, Range)>,
    /// Written: the hit records, the words set to 0, the bins, their counts.
    pub hits: Strided,
    pub zeroes: Strided,
    pub bins: Strided,
    pub counts: Strided,
}

/// How the title's program was run: over indirect arguments (clamped, one 12-byte record at
/// offset 0) or a plain dispatch of so many groups.
pub(crate) enum Groups<'a> {
    Indirect(&'a ID3D12Resource),
    Direct([u32; 3]),
}

const SOURCE: &str = r#"
#define RS "RootFlags(0), SRV(t0), SRV(t1), SRV(t2), SRV(t3), SRV(t4), SRV(t5), SRV(t6), SRV(t7), SRV(t8), SRV(t9), SRV(t10), SRV(t11), SRV(t12), UAV(u0), UAV(u1), UAV(u2), UAV(u3), UAV(u4), RootConstants(num32BitConstants=26, b0)"
ByteAddressBuffer headers : register(t0);
ByteAddressBuffer rayList : register(t1);
ByteAddressBuffer probes : register(t2);
ByteAddressBuffer words : register(t3);
ByteAddressBuffer dists : register(t4);
ByteAddressBuffer cam : register(t5);
ByteAddressBuffer cb : register(t6);
ByteAddressBuffer placed : register(t7);
ByteAddressBuffer geos : register(t8);
RaytracingAccelerationStructure sceneA : register(t9);
RaytracingAccelerationStructure sceneB : register(t10);
ByteAddressBuffer placesA : register(t11);
ByteAddressBuffer placesB : register(t12);
RWByteAddressBuffer hits : register(u0);
RWByteAddressBuffer zeroes : register(u1);
RWByteAddressBuffer bins : register(u2);
RWByteAddressBuffer binCounts : register(u3);
// Counts for the log.
RWByteAddressBuffer counts : register(u4);
cbuffer K : register(b0) {
    uint useB;
    uint headersLen, headersStride;
    uint listLen, listStride;
    uint probesLen, probesStride;
    uint wordsLen, wordsStride;
    uint distsLen, distsStride;
    uint camLen, cbLen, placedLen;
    uint geosLen, geoStride;
    uint placesALen, placesBLen;
    uint hitsLen, hitsStride;
    uint zeroesLen, zeroesStride;
    uint binsLen, binsStride;
    uint binCountsLen, binCountsStride;
};
void count(uint i, bool yes) { uint n = WaveActiveCountBits(yes); if (WaveIsFirstLane() && n) counts.InterlockedAdd(i * 4, n); }
float at(ByteAddressBuffer b, uint o) { return asfloat(b.Load(o)); }
// Element `i` of a buffer `stride` bytes apart, when it lies within `len` (2-byte elements, a
// 16-bit format's, as well as whole words).
bool within(uint i, uint stride, uint len) { return (stride == 2 || stride >= 4) && i < 0x40000000u / stride && i * stride + min(stride, 4) <= len; }
// A 16-bit element's or a word's value.
uint element(ByteAddressBuffer b, uint i, uint stride) {
    if (stride != 2) return b.Load(i * stride);
    uint w = b.Load((i * 2) & ~3u);
    return (i & 1) != 0 ? w >> 16 : w & 0xffff;
}
uint elementRW(RWByteAddressBuffer b, uint i, uint stride) {
    if (stride != 2) return b.Load(i * stride);
    uint w = b.Load((i * 2) & ~3u);
    return (i & 1) != 0 ? w >> 16 : w & 0xffff;
}
// Writes a 16-bit element (its half of the word, with atomics: the other half is another
// thread's) or a word.
void store(RWByteAddressBuffer b, uint i, uint stride, uint value) {
    if (stride != 2) { b.Store(i * stride, value); return; }
    uint shift = (i & 1) * 16;
    uint was;
    b.InterlockedAnd((i * 2) & ~3u, ~(0xffffu << shift), was);
    b.InterlockedOr((i * 2) & ~3u, (value & 0xffff) << shift, was);
}

uint geoWord(uint rec, out bool there) {
    there = geoStride >= 4 && rec * geoStride + 4 <= geosLen;
    return there ? geos.Load(rec * geoStride) : 0;
}

// Whether the title's rays take a candidate of record `rec`, and whether it is a transparent
// surface they note (see the module's notes).
bool takes(uint rec) {
    bool there;
    uint w = geoWord(rec, there);
    if (!there) return true;
    return w < 0xffc00000u && (w & 0x3d800) == 0 && (w & 0x200) == 0;
}
bool glassy(uint rec) {
    bool there;
    uint w = geoWord(rec, there);
    return there && w < 0xffc00000u && (w & 0x3d800) == 0 && (w & 0x200) != 0;
}

struct Hit {
    float t;
    uint instance;
    uint geometry;
    uint primitive;
    uint contribution;
    float2 bary;
    bool front;
    float glassT;
    uint glass;
};

bool trace(RaytracingAccelerationStructure scene, float3 o, float3 d, float tmax, out Hit h) {
    RayDesc ray;
    ray.Origin = o;
    ray.Direction = d;
    ray.TMin = 0;
    ray.TMax = tmax;
    RayQuery<RAY_FLAG_FORCE_NON_OPAQUE> q;
    q.TraceRayInline(scene, 0, 0xda, ray);
    h.glassT = tmax;
    h.glass = 31;
    while (q.Proceed()) {
        if (q.CandidateType() != CANDIDATE_NON_OPAQUE_TRIANGLE) continue;
        uint rec = q.CandidateInstanceContributionToHitGroupIndex() + q.CandidateGeometryIndex();
        if (!takes(rec)) {
            float t = q.CandidateTriangleRayT();
            if (t < h.glassT && glassy(rec)) {
                h.glassT = t;
                h.glass = q.CandidateInstanceID() & 0x3ff;
            }
            continue;
        }
        q.CommitNonOpaqueTriangleHit();
    }
    h.t = q.CommittedRayT();
    h.instance = q.CommittedInstanceIndex();
    h.geometry = q.CommittedGeometryIndex();
    h.primitive = q.CommittedPrimitiveIndex();
    h.contribution = q.CommittedInstanceContributionToHitGroupIndex();
    h.bary = q.CommittedTriangleBarycentrics();
    h.front = q.CommittedTriangleFrontFace();
    return q.CommittedStatus() == COMMITTED_TRIANGLE_HIT;
}

// The ray's length (see the module's notes).
float reach(float3 o, uint flags) {
    float far = at(cb, 0xa4);
    if (placedLen < 0x730) return far >= 0 ? far : 10000;
    uint cascades = placed.Load(0x72c);
    uint n = 0;
    float3 c;
    [loop] for (;;) {
        float4 a = asfloat(placed.Load4(0x4b0 + n * 16));
        c = float3(a.w * o.x + a.x, a.w * o.y + a.y, at(placed, 0x50c + n * 16) * o.z + a.z);
        if (all(abs(c) <= 1) || n + 1 >= cascades || n >= 8) break;
        n++;
    }
    float3 uvw = c * 0.5 + 0.5;
    float len = far;
    if (all(uvw <= 1) && all(uvw >= 0) && (flags & 8) != 0 && 0x41c + n * 16 + 4 <= placedLen) {
        len = 3.4641 * at(cb, 0xa0) * at(placed, 0x41c + n * 16) / float(max(1u, placed.Load(0x408)));
    }
    return len >= 0 ? len : 10000;
}

[RootSignature(RS)]
[numthreads(32, 1, 1)]
void main(uint3 g : SV_GroupID, uint3 l : SV_GroupThreadID) {
    if (!within(g.x, headersStride, headersLen) || cbLen < 0x120 || camLen < 0x54) return;
    uint header = element(headers, g.x, headersStride);
    // A count of 0 is 32 (the title compares the thread with count - 1, unsigned).
    if (l.x > (header >> 27) - 1) return;
    uint at0 = (header & 0x7ffffff) + l.x;
    if (!within(at0, listStride, listLen)) return;
    uint entry = element(rayList, at0, listStride);
    uint probe = entry & 0xffff;
    uint rayNo = entry >> 16;
    uint i = probe * 128 + rayNo;
    count(0, true);
    if (probesStride < 12 || probe * probesStride + 12 > probesLen || !within(i, wordsStride, wordsLen)) return;
    uint3 pw = probes.Load3(probe * probesStride);
    float depth = asfloat(pw.y);
    uint rw = element(words, i, wordsStride);
    if (rw > 0x3fffffffu || !(depth >= 0)) return;
    count(1, true);
    uint flags = pw.x >> 26;
    float x = (float(pw.x & 0x1fff) + 0.5) * at(cam, 0x4c) * 2 - 1;
    float y = 1 - 2 * (float((pw.x >> 13) & 0x1fff) + 0.5) * at(cam, 0x50);
    float3 v = float3(at(cam, 0x10) * x + at(cam, 0x14) * y + at(cam, 0x18),
                      at(cam, 0x1c) * x + at(cam, 0x20) * y + at(cam, 0x24),
                      at(cam, 0x28) * x + at(cam, 0x2c) * y + at(cam, 0x30));
    float3 p = v * depth;
    // The direction: 13 and 13 bits of concentric octahedral.
    float ox = float(rw & 0x1fff) * (1.0 / 4095.0) * 2 - 1;
    float oy = float((rw >> 13) & 0x1fff) * (1.0 / 4095.0) * 2 - 1;
    float z0 = 1 - abs(ox) - abs(oy);
    float r = 1 - abs(z0);
    float phi = r != 0 ? ((abs(oy) - abs(ox)) / r + 1) * 0.7853982 : 0;
    float s = sqrt(max(0, 2 - r * r)) * r;
    float3 d = float3((ox < 0 ? -1 : 1) * abs(cos(phi)) * s, (oy < 0 ? -1 : 1) * abs(sin(phi)) * s, (z0 < 0 ? -1 : 1) * (1 - r * r));
    // Where the ray starts (see the module's notes).
    bool kind3 = (pw.z & 0x07000000) == 0x03000000 && (flags & 4) == 0;
    float off = 0;
    if (kind3 && within(i, distsStride, distsLen)) {
        uint raw = element(dists, i, distsStride);
        float dist = distsStride == 2 ? f16tof32(raw) : asfloat(raw);
        off = min(lerp(at(cb, 0x110), at(cb, 0x114), saturate(dist * at(cb, 0x118) + at(cb, 0x11c))), dist);
    }
    if (rayNo > 0x77 && (flags & 1) != 0) off = kind3 ? 0.08 : 0.02;
    float3 o = p + d * off;
    if (off == 0) o -= normalize(p) * at(cb, 0x64);
    if (any(!isfinite(o)) || any(!isfinite(d))) return;
    float tmax = reach(o, flags);
    o += d * 1e-4;
    count(2, true);
    float radius = placedLen >= 0x7cc ? abs(at(placed, 0x7c8)) : 0;
    float far2 = dot(o, o);
    Hit h;
    bool hit;
    uint walkedA;
    if (useB == 0 || far2 > radius * radius) {
        hit = trace(sceneA, o, d, tmax, h);
        walkedA = 1;
    } else {
        count(3, true);
        hit = trace(sceneB, o, d, tmax, h);
        walkedA = 0;
        if (!hit) {
            float b = dot(o, d);
            float leave = radius > 0 ? sqrt(max(0, b * b - (far2 - radius * radius))) - b : 0;
            if (tmax - leave > 0) {
                float nearT = h.glassT;
                uint nearGlass = h.glass;
                hit = trace(sceneA, o + d * leave, d, tmax - leave, h);
                h.t += leave;
                h.glassT += leave;
                if (nearT <= h.glassT) { h.glassT = nearT; h.glass = nearGlass; }
                walkedA = 1;
            }
        }
    }
    count(4, hit);
    if (!hit) return;
    count(5, walkedA != 0);
    if (h.geometry >= 0x3ff) return;
    uint rec = (h.contribution + h.geometry) & 0x3fff;
    bool there;
    if (geoWord(rec, there) >= 0xffc00000u && there) { count(6, true); return; }
    uint placeAt = h.instance * 4;
    if (placeAt + 4 > (walkedA != 0 ? placesALen : placesBLen)) { count(7, true); return; }
    uint place = walkedA != 0 ? placesA.Load(placeAt) : placesB.Load(placeAt);
    if (hitsStride < 4 || binCountsStride < 4 || !within(3 * i + 2, hitsStride, hitsLen) || !within(i, zeroesStride, zeroesLen) || !within(i, binsStride, binsLen)) return;
    uint glass = h.glassT <= h.t ? h.glass : 31;
    count(9, glass != 31);
    uint a = (f32tof16(h.t) & 0x7fff) | (uint(saturate(h.bary.y) * 2047) << 16) | (glass << 27);
    uint bw = (h.geometry & 0x3ff) | ((place & 0x7fff) << 17);
    uint c = uint(saturate(h.bary.x) * 2047) | ((h.primitive << 11) & 0x0ffff800) | (walkedA << 29)
        | (h.front ? 0x40000000u : 0) | 0x80000000u;
    hits.Store(3 * i * hitsStride, a);
    hits.Store((3 * i + 1) * hitsStride, bw);
    hits.Store((3 * i + 2) * hitsStride, c);
    store(zeroes, i, zeroesStride, 0);
    // Out of the miss bin the title counted the ray in, into the hit's.
    uint was = elementRW(bins, i, binsStride) & 0xffff;
    if (was != 0xffff && within(was, binCountsStride, binCountsLen)) binCounts.InterlockedAdd(was * binCountsStride, 0xffffffffu);
    store(bins, i, binsStride, rec);
    if (within(rec, binCountsStride, binCountsLen)) binCounts.InterlockedAdd(rec * binCountsStride, 1);
    count(8, true);
}
"#;

/// Bytes of the counts buffer.
const COUNTS: u64 = 256;

struct Pass {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
    signature: ID3D12CommandSignature,
    counts: ID3D12Resource,
    back: ID3D12Resource,
}

// SAFETY: D3D12 objects are free-threaded.
unsafe impl Send for Pass {}
// SAFETY: as above; only read after it is made.
unsafe impl Sync for Pass {}

fn make(device: &ID3D12Device) -> Option<Pass> {
    let code = crate::hlsl::dxc_compile_for("dxr probes", SOURCE, "main", "cs_6_6")
        .inspect_err(|e| tracing::warn!(error = %e, "dxr probes: the pass did not compile (DXC with shader model 6.6)"))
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
            .inspect_err(|e| tracing::warn!(error = %e, "dxr probes: the pipeline was refused"))
            .ok()?;
        let argument = D3D12_INDIRECT_ARGUMENT_DESC { Type: D3D12_INDIRECT_ARGUMENT_TYPE_DISPATCH, ..Default::default() };
        let desc = D3D12_COMMAND_SIGNATURE_DESC { ByteStride: 12, NumArgumentDescs: 1, pArgumentDescs: &argument, NodeMask: 0 };
        let mut signature: Option<ID3D12CommandSignature> = None;
        device.CreateCommandSignature(&desc, None, &mut signature).ok()?;
        let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let mut desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: COUNTS,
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
            tracing::info!("dxr probes: the indirect light's rays are traced with the card's ray units");
        }
        made
    })
    .as_ref()
}

/// Records the pass on `list` over the same groups as the title's program. Whether it
/// recorded: the list's compute state is then ours.
pub(crate) fn rays(list: &crate::host::HostList, inputs: &Inputs, groups: Groups<'_>) -> bool {
    // `SIXMOON_AB=<s>,SIXMOON_DXR_PROBES_WRITE` (diagnostics): the pass on and off in turns.
    #[cfg(feature = "diagnostics")]
    if crate::ab::pick("SIXMOON_DXR_PROBES_WRITE") == Some(false) {
        return false;
    }
    let Some(p) = pass() else { return false };
    let barrier = || D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 { UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER { pResource: std::mem::ManuallyDrop::new(None) }) },
    };
    let len = |n: u64| n.min(u64::from(u32::MAX)) as u32;
    let (b_scene, b_places) = inputs.scene_b.unwrap_or(inputs.scene_a);
    let s = |b: &Strided| [len(b.range.len), len(b.stride)];
    let mut constants: Vec<u32> = vec![u32::from(inputs.scene_b.is_some())];
    for b in [&inputs.headers, &inputs.list, &inputs.probes, &inputs.words, &inputs.distances] {
        constants.extend(s(b));
    }
    constants.extend([len(inputs.cam.len), len(inputs.constants.len), len(inputs.placed.len)]);
    constants.extend(s(&inputs.geometries));
    constants.extend([len(inputs.scene_a.1.len), len(b_places.len)]);
    for b in [&inputs.hits, &inputs.zeroes, &inputs.bins, &inputs.counts] {
        constants.extend(s(b));
    }
    debug_assert_eq!(constants.len(), 26);
    let l = &list.list;
    // SAFETY: an open list; the buffers are host copies and structures of ours, live while the
    // list runs.
    unsafe {
        // After the title's writes of the same records and counts.
        l.ResourceBarrier(&[barrier()]);
        l.SetComputeRootSignature(&p.root);
        l.SetPipelineState(&p.pso);
        let read = [
            inputs.headers.range.gpu,
            inputs.list.range.gpu,
            inputs.probes.range.gpu,
            inputs.words.range.gpu,
            inputs.distances.range.gpu,
            inputs.cam.gpu,
            inputs.constants.gpu,
            inputs.placed.gpu,
            inputs.geometries.range.gpu,
            inputs.scene_a.0,
            b_scene,
            inputs.scene_a.1.gpu,
            b_places.gpu,
        ];
        for (i, gpu) in read.into_iter().enumerate() {
            l.SetComputeRootShaderResourceView(i as u32, gpu);
        }
        let written = [inputs.hits.range.gpu, inputs.zeroes.range.gpu, inputs.bins.range.gpu, inputs.counts.range.gpu, p.counts.GetGPUVirtualAddress()];
        for (i, gpu) in written.into_iter().enumerate() {
            l.SetComputeRootUnorderedAccessView((read.len() + i) as u32, gpu);
        }
        l.SetComputeRoot32BitConstants((read.len() + written.len()) as u32, constants.len() as u32, constants.as_ptr().cast(), 0);
        match groups {
            Groups::Indirect(args) => l.ExecuteIndirect(&p.signature, 1, args, 0, None, 0),
            Groups::Direct([x, y, z]) => l.Dispatch(x, y, z),
        }
        // Before the title's programs that read them.
        l.ResourceBarrier(&[barrier()]);
    }
    report(list, p);
    static RAN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = RAN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if n == 0 || n.is_power_of_two() {
        tracing::info!(
            times = n + 1,
            near = inputs.scene_b.is_some(),
            strides = ?[inputs.headers.stride, inputs.list.stride, inputs.probes.stride, inputs.words.stride, inputs.distances.stride, inputs.geometries.stride, inputs.hits.stride, inputs.zeroes.stride, inputs.bins.stride, inputs.counts.stride],
            "dxr probes: the indirect light's rays traced"
        );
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
    // and read whole. Then a new copy of the counts after the pass on this open list.
    unsafe {
        if last != 0 && p.back.Map(0, Some(&D3D12_RANGE { Begin: 0, End: COUNTS as usize }), Some(&mut at)).is_ok() && !at.is_null() {
            let c = std::slice::from_raw_parts(at as *const u32, 16);
            static BEFORE: std::sync::Mutex<[u32; 16]> = std::sync::Mutex::new([0; 16]);
            let mut before = BEFORE.lock().unwrap_or_else(|e| e.into_inner());
            let d: [u32; 16] = std::array::from_fn(|i| c[i].wrapping_sub(before[i]));
            before.copy_from_slice(c);
            p.back.Unmap(0, None);
            tracing::info!(
                entries = d[0], rays = d[1], traced = d[2], near_first = d[3], hit = d[4], hit_world = d[5],
                no_record = d[6], no_place = d[7], written = d[8], behind_glass = d[9],
                "dxr probes: what the pass did (about the last 10 s)"
            );
        }
        let l = &list.list;
        let to = |before, after| crate::host::transition(&p.counts, before, after);
        l.ResourceBarrier(&[to(D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
        l.CopyBufferRegion(&p.back, 0, &p.counts, 0, COUNTS);
        l.ResourceBarrier(&[to(D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)]);
    }
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    #[test]
    fn the_pass_compiles_where_dxc_is() {
        match crate::hlsl::dxc_compile_for("dxr probes", super::SOURCE, "main", "cs_6_6") {
            Ok(code) => assert!(crate::hlsl::is_dxil(&code)),
            // No DXC on this machine (a bare runner): nothing to check.
            Err(e) => eprintln!("no DXC: {e}"),
        }
    }
}
