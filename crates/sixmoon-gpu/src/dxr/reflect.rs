//! The reflection rays traced with the card's own ray units (`SIXMOON_DXR_REFLECT=1`, off by
//! default; it needs the mirror, `SIXMOON_DXR_MIRROR=1`, whose structures it traces).
//!
//! The title's program for them, `sr_tracing:CS_RaytraceVBuffer_RayBinning_ShaderBinning_Mixed_WithFar`
//! (6d7fe7745ab9c6d8), runs as before: with the console's builder off its rays find nothing, it
//! writes every ray's record as a miss and counts the misses into their shading bin. Right after
//! it, over the same bins (the same indirect arguments), this pass traces those rays again
//! against the host's structures and, where one hits, writes the record the title's program
//! would have written, so that the title's own programs after it (the shading bins, the
//! per-material resolve, the denoisers) shade the hit as they would on the console.
//!
//! What the title's program does, read from its native code (2 December 2026):
//! - group `g` is a bin: its header (table 1 at 0x40, a typed `u32` buffer) gives a count
//!   (`>> 27`, 0 meaning 32) and the offset (`& 0x7ffffff`) of its pixels in the list (table 1
//!   at 0x60): x in the low 16 bits, y in the high 16, in the trace grid;
//! - the ray word (table 1 at 0x280, `R32_UINT`) at the pixel: `!0` no ray; a ray only with bit
//!   29 clear and bit 31 set; bits 0 to 23 the surface's normal (12 and 12 bits of octahedral),
//!   bits 30 and 31 the kind, bit 27 kept into the record;
//! - the point: the trace grid's pixel, or (when the grid's width, word `mode * 4` of the
//!   constants at table 0 0x1020, is not the full one, word `12 + mode * 4`) the full picture's
//!   pixel picked by a hash; `V = rows(cam) * (2u - 1, 1 - 2v, 1)` (camera constants table 1
//!   at 0xc0, as the far shadows'), `P = V * depth` (table 1 at 0x140, linear), the origin
//!   `0.9995 P`, the ray the view reflected about the normal, 10 km long;
//! - two top levels: `A` (table 1 at 0x20, the whole world) and `B` (at 0x80, what lies within
//!   `r` of the camera, `r` = word 0x1f2 of table 0 at 0x320). From a point farther than `r`
//!   the ray walks `A`; from a nearer one it walks `B` and, missing, `A` from where it leaves the
//!   sphere. Instance mask 0xd5, 0xc5 for mode 2 (user data 6, water);
//! - a candidate's geometry record (table 0 at 0x240, word 0 of `contribution + geometry`) skips
//!   it with bit 12, or with bit 9 when none of bits 11 and 14 to 17 is set (transparent: the
//!   nearest one is noted and the ray goes on); word 0 from 0xffc00000 is no record;
//! - the transparent surface noted (0x12c0 to 0x1310, 0x1c04 to 0x1c18): when it lies no farther
//!   than the hit, its instance id's low bits go into bits 27 to 31 of the record's first word,
//!   which are 31 otherwise (the title reads its tint by them afterwards);
//! - a hit's record at `3 i` of table 1 at 0x200 (`i = x + width * y`, the trace grid's width as
//!   a float), three words: `f16(t) | v * 2047 << 16 | 31 << 27`, `geometry | instance << 17`
//!   (the instance's place in the title's list), `u * 2047 | primitive << 11 | ray word bit 27
//!   << 28 | (walked A) << 29 | front face << 30 | 1 << 31`; word `i` of table 1 at 0x1c0 set
//!   to 0, the distance into the first channel of table 1 at 0x240;
//! - the shading bin, `(contribution + geometry) & 0x3fff`, into table 1 at 0x260 and counted:
//!   plain and counted at table 1 at 0x1e0 when user data 8 is 0 or the ray is of kind 3 and
//!   bit `mode` of constant word 0xb0 is set, otherwise with bit 15 and counted at 0x160. A miss
//!   is counted at 0x1e0 in the bin of constant word 0x9c (when not 0xffff): a ray this pass
//!   turns into a hit is taken out of it.
//!
//! - a candidate taken whose instance has bit 23 of its id is alpha-tested (read 2 December
//!   2026, 0x1374 to 0x1a88): with its record `r`, the view heap's buffer in slot `r` word 3
//!   (`I`), in slot word 4 (`V`) and the texture in slot word 13; `I`'s words 0 and 1 `(d0, d1)`,
//!   `base = ((d0 << 4) & 0x1ffff0) + 12`, the primitive's word `p` at `base + 4 * primitive`, a
//!   pair `(h0, h1)` at `((p >> 17) & 0x7ff0) + 12`, the 16-bit indices from
//!   `base + 4 d1 + 2 (((h0 << 2) & 0x10000) | (h1 & 0xffff))` at the bytes `(p << 1) & 0xfe`,
//!   `(p >> 6) & 0xfe` and `(p >> 13) & 0xfe` (the first and last swapped with bit 6 of the
//!   record's word 1); `V`'s word 3 `w` gives the coordinates: `(w >> 7) & 0x1fffffc` on,
//!   `(w >> 3) & 60` apart, two floats when `w & 15` is 2, else two 16-bit signed normalized
//!   scaled by `V`'s word 31; interpolated, scaled by the record's words 17 and 18 and moved by
//!   19 and 20; the texture's alpha at level
//!   `min(max(0, log2(2 s t) + 7), max(0, log2(min(w, h)) - 6))` (`s` constant word 0x9e, `t`
//!   the candidate's distance; 3 for a record of kind 3)
//!   from 0.1 on takes it, below lets the ray through; after `BUDGET` let through (a kind 3
//!   record spends them all) the rest are taken untested;
//!
//! shortcut: nothing is written for emission
//! (its picture is 1x1 here), the alpha test's budget is a constant (the title's comes from its
//! user data) and its sampler a linear wrapping one.

use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::*;

/// Whether the reflection rays are traced here (`SIXMOON_DXR_REFLECT=1`, with the mirror).
pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| super::mirror::on() && super::part("SIXMOON_DXR_REFLECT"))
}

/// The title's program this pass follows.
pub(crate) const RAYS: &str = "6d7fe7745ab9c6d8";

/// A host buffer range: GPU address and the bytes that may be read or written there.
#[derive(Clone, Copy)]
pub(crate) struct Range {
    pub gpu: u64,
    pub len: u64,
}

/// What the pass reads and writes, found at the title's dispatch.
pub(crate) struct Inputs {
    /// The depth (shader view), the ray words, the distances, the bins (unordered).
    pub depth: D3D12_GPU_DESCRIPTOR_HANDLE,
    pub words: D3D12_GPU_DESCRIPTOR_HANDLE,
    pub distances: D3D12_GPU_DESCRIPTOR_HANDLE,
    pub bins: D3D12_GPU_DESCRIPTOR_HANDLE,
    /// Read: the bins' headers, the pixel list, the camera's constants, the tracing constants,
    /// the placed constants (the sphere's radius), the geometry records and their stride.
    pub headers: Range,
    pub pixels: Range,
    pub cam: Range,
    pub constants: Range,
    pub placed: Range,
    pub geometries: Range,
    pub geometry_stride: u64,
    /// The host top levels `A` and (when built) `B`, with the title's place of each host
    /// instance.
    pub scene_a: (u64, Range),
    pub scene_b: Option<(u64, Range)>,
    /// Written: the hit records, the words set to 0 on a hit, the two bins' counts.
    pub hits: Range,
    pub zeroes: Range,
    pub primary: Range,
    pub secondary: Range,
    /// User data 6 (0, 1 or 2) and 8.
    pub mode: u32,
    pub user8: u32,
    /// The title's slots of the view heap the alpha test may read (0: no alpha test).
    pub views: u32,
}

const SOURCE: &str = r#"
#ifndef BUDGET
#define BUDGET 8
#endif
#define RS "RootFlags(CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED), DescriptorTable(SRV(t0)), DescriptorTable(UAV(u0)), DescriptorTable(UAV(u1)), DescriptorTable(UAV(u2)), SRV(t1), SRV(t2), SRV(t3), SRV(t4), SRV(t5), SRV(t6), SRV(t7), SRV(t8), SRV(t9), SRV(t10), UAV(u3), UAV(u4), UAV(u5), UAV(u6), UAV(u7), RootConstants(num32BitConstants=18, b0), StaticSampler(s0, filter=FILTER_MIN_MAG_MIP_LINEAR)"
Texture2D<float> depthTex : register(t0);
RWTexture2D<uint> wordTex : register(u0);
RWTexture2D<float2> distTex : register(u1);
RWTexture2D<uint> binTex : register(u2);
ByteAddressBuffer headers : register(t1);
ByteAddressBuffer pixels : register(t2);
ByteAddressBuffer cam : register(t3);
ByteAddressBuffer cb : register(t4);
ByteAddressBuffer placed : register(t5);
ByteAddressBuffer geos : register(t6);
RaytracingAccelerationStructure sceneA : register(t7);
RaytracingAccelerationStructure sceneB : register(t8);
ByteAddressBuffer placesA : register(t9);
ByteAddressBuffer placesB : register(t10);
RWByteAddressBuffer hits : register(u3);
RWByteAddressBuffer zeroes : register(u4);
RWByteAddressBuffer primary : register(u5);
RWByteAddressBuffer secondary : register(u6);
// Counts for the log.
RWByteAddressBuffer counts : register(u7);
cbuffer K : register(b0) {
    uint mode;
    uint useB;
    uint geoStride;
    uint user8;
    uint headersLen;
    uint pixelsLen;
    uint camLen;
    uint cbLen;
    uint placedLen;
    uint geosLen;
    uint placesALen;
    uint placesBLen;
    uint hitsLen;
    uint zeroesLen;
    uint primaryLen;
    uint secondaryLen;
    // The title's slots of the view heap (0: no alpha test) and where their raw twins start.
    uint views;
    uint rawBase;
};
SamplerState linearWrap : register(s0);
void count(uint i, bool yes) { uint n = WaveActiveCountBits(yes); if (WaveIsFirstLane() && n) counts.InterlockedAdd(i * 4, n); }
float at(ByteAddressBuffer b, uint o) { return asfloat(b.Load(o)); }

// Whether the title's rays take a candidate of record `rec` (see the module's notes).
// Whether a candidate of record `rec` is a transparent surface the title notes.
bool glassy(uint rec) {
    uint off = rec * geoStride;
    if (geoStride < 4 || off + 4 > geosLen) return false;
    uint w = geos.Load(off);
    return w < 0xffc00000u && (w & 0x1000) == 0 && (w & 0x3c800) == 0 && (w & 0x200) != 0;
}

bool takes(uint rec) {
    uint off = rec * geoStride;
    if (geoStride < 4 || off + 4 > geosLen) return true;
    uint w = geos.Load(off);
    if (w >= 0xffc00000u) return false;
    if ((w & 0x1000) != 0) return false;
    if ((w & 0x3c800) == 0 && (w & 0x200) != 0) return false;
    return true;
}

// The view heap's buffer in slot `i` read as raw bytes (its raw twin where there are some).
ByteAddressBuffer raw(uint i) {
    return ResourceDescriptorHeap[NonUniformResourceIndex(rawBase != 0 ? (rawBase | min(i, rawBase - 1)) : i)];
}

uint half16(ByteAddressBuffer b, uint o) {
    uint w = b.Load(o & 0x7ffffffc);
    return ((o >> 1) & 1) != 0 ? w >> 16 : w & 0xffff;
}

float2 coords(ByteAddressBuffer v, uint w, uint index) {
    uint o = index * ((w >> 3) & 60) + ((w >> 7) & 0x1fffffc);
    if ((w & 15) == 2) return asfloat(v.Load2(o));
    uint p = v.Load(o);
    float2 s = float2(int2(p << 16, p) >> 16);
    return max(s / 32767.0, -1) * asfloat(v.Load(124));
}

// The alpha test of a candidate of record `rec` (see the module's notes): 1 taken, 0 let
// through, 2 not tested (the record or its views are not there: taken). `spent` counts the
// candidates let through.
uint alphaTest(uint rec, uint primitive, float2 bary, float t, inout uint spent) {
    uint off = rec * geoStride;
    if (views == 0 || geoStride < 84 || off + 84 > geosLen) return 2;
    uint w0 = geos.Load(off);
    uint w1 = geos.Load(off + 4);
    uint ib = geos.Load(off + 12);
    uint vb = geos.Load(off + 16);
    uint tex = geos.Load(off + 52);
    if (ib >= views || vb >= views || tex >= views) return 2;
    ByteAddressBuffer I = raw(ib);
    uint2 d = I.Load2(0);
    uint base = ((d.x << 4) & 0x1ffff0) + 12;
    uint p = I.Load(base + primitive * 4);
    uint2 h = I.Load2(((p >> 17) & 0x7ff0) + 12);
    uint list = base + d.y * 4 + ((((h.x << 2) & 0x10000) | (h.y & 0xffff)) << 1);
    uint i0 = half16(I, list + ((p << 1) & 0xfe));
    uint i1 = half16(I, list + ((p >> 6) & 0xfe));
    uint i2 = half16(I, list + ((p >> 13) & 0xfe));
    if (((w1 >> 6) & 1) != 0) { uint s = i0; i0 = i2; i2 = s; }
    ByteAddressBuffer V = raw(vb);
    uint w = V.Load(12);
    float2 uv = (1 - bary.x - bary.y) * coords(V, w, i0) + bary.x * coords(V, w, i1) + bary.y * coords(V, w, i2);
    float4 st = asfloat(geos.Load4(off + 68));
    uv = uv * st.xy + st.zw;
    Texture2D<float4> T = ResourceDescriptorHeap[NonUniformResourceIndex(tex)];
    uint tw, th, levels;
    T.GetDimensions(0, tw, th, levels);
    bool kind3 = (w0 & 7) == 3;
    float spread = cbLen >= 0x27c ? at(cb, 0x278) : 0;
    float lod = kind3 ? 3 : min(max(0, log2(2 * spread * t) + 7), max(0, log2(float(max(1, min(tw, th)))) - 6));
    if (T.SampleLevel(linearWrap, uv, lod).a >= 0.1) return 1;
    spent += kind3 ? BUDGET : 1;
    return 0;
}

struct Hit {
    float t;
    uint instance;
    uint geometry;
    uint primitive;
    uint contribution;
    float2 bary;
    bool front;
    // The nearest transparent surface met (its distance; its instance id's low bits, 31 none).
    float glassT;
    uint glass;
};

bool trace(RaytracingAccelerationStructure scene, float3 o, float3 d, float tmax, uint mask, out Hit h) {
    RayDesc ray;
    ray.Origin = o;
    ray.Direction = d;
    ray.TMin = 0;
    ray.TMax = tmax;
    RayQuery<RAY_FLAG_FORCE_NON_OPAQUE> q;
    q.TraceRayInline(scene, 0, mask, ray);
    uint spent = 0;
    h.glassT = tmax;
    h.glass = 31;
    while (q.Proceed()) {
        if (q.CandidateType() != CANDIDATE_NON_OPAQUE_TRIANGLE) continue;
        uint contribution = q.CandidateInstanceContributionToHitGroupIndex();
        uint geometry = q.CandidateGeometryIndex();
        if (!takes(contribution + geometry)) {
            float t = q.CandidateTriangleRayT();
            if (t < h.glassT && glassy(contribution + geometry)) {
                h.glassT = t;
                h.glass = q.CandidateInstanceID() & 0x3ff;
            }
            continue;
        }
        if (((q.CandidateInstanceID() >> 23) & 1) != 0 && spent < BUDGET) {
            uint r = alphaTest((contribution & 0x3fff) + geometry, q.CandidatePrimitiveIndex(), q.CandidateTriangleBarycentrics(), q.CandidateTriangleRayT(), spent);
            count(12 + r, true);
            if (r == 0) continue;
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

[RootSignature(RS)]
[numthreads(32, 1, 1)]
void main(uint3 g : SV_GroupID, uint3 l : SV_GroupThreadID) {
    if (g.x * 4 + 4 > headersLen || mode > 2 || cbLen < 0x2c4) return;
    uint header = headers.Load(g.x * 4);
    // A count of 0 is 32 (the title compares the thread with count - 1, unsigned).
    if (l.x > (header >> 27) - 1) return;
    uint entry = ((header & 0x7ffffff) + l.x) * 4;
    if (entry + 4 > pixelsLen) return;
    uint px = pixels.Load(entry);
    uint2 grid = uint2(px & 0xffff, px >> 16);
    uint word = wordTex[grid];
    count(0, true);
    if (word == 0xffffffffu || ((word >> 29) & 1) != 0 || ((word >> 30) & 2) == 0) return;
    count(1, true);
    // The full picture's pixel of the camera ray.
    float width = at(cb, mode * 16);
    uint2 full = grid;
    if (width != at(cb, 0x30 + mode * 16)) {
        uint sx = uint(round(at(cb, mode * 16 + 8) * at(cb, (mode + 3) * 16)));
        uint sy = uint(round(at(cb, mode * 16 + 12) * at(cb, (mode + 3) * 16 + 4)));
        uint vx = sx * grid.x;
        uint vy = sy * grid.y;
        const uint M = 0x19660d;
        const uint C = 0x3c6ef35f;
        uint h9 = vy * M + C;
        uint h10 = (h9 + vx) * M + C;
        uint h12 = h10 >> 16;
        h9 = h10 * M + h9;
        h9 = h9 ^ (h9 >> 16);
        h10 = (h12 ^ h10) + h9 * M;
        h9 = h10 * M + h9;
        uint jx = ((h10 >> 16) ^ h10) + cb.Load((mode + 32) * 16);
        uint jy = ((h9 >> 16) ^ h9) + cb.Load((mode + 32) * 16 + 4);
        full = uint2(vx + (jx & 1), vy + (jy & 1));
    }
    if (camLen < 0x54) return;
    float x = (float(full.x) + 0.5) * at(cam, 0x4c) * 2 - 1;
    float y = 1 - 2 * (float(full.y) + 0.5) * at(cam, 0x50);
    float3 v = float3(at(cam, 0x10) * x + at(cam, 0x14) * y + at(cam, 0x18),
                      at(cam, 0x1c) * x + at(cam, 0x20) * y + at(cam, 0x24),
                      at(cam, 0x28) * x + at(cam, 0x2c) * y + at(cam, 0x30));
    float3 o = v * depthTex[grid] * 0.9995;
    // The normal: 12 and 12 bits of octahedral.
    float ox = float(word & 0xfff) * (1.0 / 4095.0) * 2 - 1;
    float oy = float((word >> 12) & 0xfff) * (1.0 / 4095.0) * 2 - 1;
    float nz = 1 - abs(ox) - abs(oy);
    float fold = saturate(-nz);
    ox += ox >= 0 ? -fold : fold;
    oy += oy >= 0 ? -fold : fold;
    float3 n = normalize(float3(ox, oy, nz));
    float3 e = -normalize(v);
    float3 d = 2 * dot(e, n) * n - e;
    if (any(!isfinite(o)) || any(!isfinite(d))) return;
    count(2, true);
    uint mask = mode == 2 ? 0xc5 : 0xd5;
    float radius = placedLen >= 0x7cc ? abs(at(placed, 0x7c8)) : 0;
    float far2 = dot(o, o);
    Hit h;
    bool hit;
    uint walkedA;
    if (useB == 0 || far2 > radius * radius) {
        hit = trace(sceneA, o, d, 10000, mask, h);
        walkedA = 1;
    } else {
        count(3, true);
        hit = trace(sceneB, o, d, 10000, mask, h);
        walkedA = 0;
        if (!hit) {
            float b = dot(o, d);
            float leave = radius > 0 ? sqrt(max(0, b * b - (far2 - radius * radius))) - b : 0;
            if (10000 - leave > 0) {
                float nearT = h.glassT;
                uint nearGlass = h.glass;
                hit = trace(sceneA, o + d * leave, d, 10000 - leave, mask, h);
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
    uint off = rec * geoStride;
    if (geoStride >= 4 && off + 4 <= geosLen && geos.Load(off) >= 0xffc00000u) { count(6, true); return; }
    uint placeAt = h.instance * 4;
    if (placeAt + 4 > (walkedA != 0 ? placesALen : placesBLen)) { count(7, true); return; }
    uint place = walkedA != 0 ? placesA.Load(placeAt) : placesB.Load(placeAt);
    float fi = float(grid.x) + width * float(grid.y);
    uint i3 = uint(3.0 * fi);
    uint i = uint(fi);
    if ((i3 + 3) * 4 > hitsLen || (i + 1) * 4 > zeroesLen) return;
    uint glass = h.glassT <= h.t ? h.glass : 31;
    count(15, glass != 31);
    uint a = (f32tof16(h.t) & 0x7fff) | (uint(saturate(h.bary.y) * 2047) << 16) | (glass << 27);
    uint bw = (h.geometry & 0x3ff) | ((place & 0x7fff) << 17);
    uint c = uint(saturate(h.bary.x) * 2047) | ((h.primitive << 11) & 0x0ffff800) | (((word >> 27) & 1) << 28)
        | (walkedA << 29) | (h.front ? 0x40000000u : 0) | 0x80000000u;
    hits.Store3(i3 * 4, uint3(a, bw, c));
    zeroes.Store(i * 4, 0);
    float2 old = distTex[grid];
    distTex[grid] = float2(h.t, old.y);
    // Out of the miss bin the title counted the ray in, into the hit's.
    uint missBin = cb.Load(0x270);
    if (missBin != 0xffff && (missBin + 1) * 4 <= secondaryLen) secondary.InterlockedAdd(missBin * 4, 0xffffffffu);
    bool second = user8 == 0 || ((word >> 30) == 3 && ((cb.Load(0x2c0) >> mode) & 1) != 0);
    if (second) {
        binTex[grid] = rec;
        if ((rec + 1) * 4 <= secondaryLen) secondary.InterlockedAdd(rec * 4, 1);
    } else {
        binTex[grid] = rec | 0x8000;
        if ((rec + 1) * 4 <= primaryLen) primary.InterlockedAdd(rec * 4, 1);
    }
    count(8, true);
    count(9 + mode, true);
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
    let code = crate::hlsl::dxc_compile_for("dxr reflections", SOURCE, "main", "cs_6_6")
        .inspect_err(|e| tracing::warn!(error = %e, "dxr reflections: the pass did not compile (DXC with shader model 6.6)"))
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
            .inspect_err(|e| tracing::warn!(error = %e, "dxr reflections: the pipeline was refused"))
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
            tracing::info!("dxr reflections: the reflection rays are traced with the card's ray units");
        }
        made
    })
    .as_ref()
}

/// Records the pass on `list` over the bins of the clamped dispatch arguments `args` (one
/// 12-byte record at offset 0). Whether it recorded: the list's compute state is then ours.
pub(crate) fn rays(list: &crate::host::HostList, inputs: &Inputs, args: &ID3D12Resource) -> bool {
    // `SIXMOON_AB=<s>,SIXMOON_DXR_REFLECT_WRITE` (diagnostics): the pass on and off in turns,
    // to compare the same scene with and without the hits.
    #[cfg(feature = "diagnostics")]
    if crate::ab::pick("SIXMOON_DXR_REFLECT_WRITE") == Some(false) {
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
    // `SIXMOON_AB=<s>,SIXMOON_DXR_REFLECT_ALPHA` (diagnostics): the alpha test on and off in turns.
    #[cfg(feature = "diagnostics")]
    let views = if crate::ab::pick("SIXMOON_DXR_REFLECT_ALPHA") == Some(false) { 0 } else { inputs.views };
    #[cfg(not(feature = "diagnostics"))]
    let views = inputs.views;
    let constants: [u32; 18] = [
        inputs.mode,
        u32::from(inputs.scene_b.is_some()),
        len(inputs.geometry_stride),
        inputs.user8,
        len(inputs.headers.len),
        len(inputs.pixels.len),
        len(inputs.cam.len),
        len(inputs.constants.len),
        len(inputs.placed.len),
        len(inputs.geometries.len),
        len(inputs.scene_a.1.len),
        len(b_places.len),
        len(inputs.hits.len),
        len(inputs.zeroes.len),
        len(inputs.primary.len),
        len(inputs.secondary.len),
        views,
        sixmoon_shader::emit::raw_views(),
    ];
    let l = &list.list;
    // SAFETY: an open list whose view heap is the title's (the handles are in it); the buffers
    // are host copies and structures of ours, live while the list runs.
    unsafe {
        // After the title's writes of the same records and counts.
        l.ResourceBarrier(&[barrier()]);
        l.SetComputeRootSignature(&p.root);
        l.SetPipelineState(&p.pso);
        l.SetComputeRootDescriptorTable(0, inputs.depth);
        l.SetComputeRootDescriptorTable(1, inputs.words);
        l.SetComputeRootDescriptorTable(2, inputs.distances);
        l.SetComputeRootDescriptorTable(3, inputs.bins);
        l.SetComputeRootShaderResourceView(4, inputs.headers.gpu);
        l.SetComputeRootShaderResourceView(5, inputs.pixels.gpu);
        l.SetComputeRootShaderResourceView(6, inputs.cam.gpu);
        l.SetComputeRootShaderResourceView(7, inputs.constants.gpu);
        l.SetComputeRootShaderResourceView(8, inputs.placed.gpu);
        l.SetComputeRootShaderResourceView(9, inputs.geometries.gpu);
        l.SetComputeRootShaderResourceView(10, inputs.scene_a.0);
        l.SetComputeRootShaderResourceView(11, b_scene);
        l.SetComputeRootShaderResourceView(12, inputs.scene_a.1.gpu);
        l.SetComputeRootShaderResourceView(13, b_places.gpu);
        l.SetComputeRootUnorderedAccessView(14, inputs.hits.gpu);
        l.SetComputeRootUnorderedAccessView(15, inputs.zeroes.gpu);
        l.SetComputeRootUnorderedAccessView(16, inputs.primary.gpu);
        l.SetComputeRootUnorderedAccessView(17, inputs.secondary.gpu);
        l.SetComputeRootUnorderedAccessView(18, p.counts.GetGPUVirtualAddress());
        l.SetComputeRoot32BitConstants(19, 18, constants.as_ptr().cast(), 0);
        l.ExecuteIndirect(&p.signature, 1, args, 0, None, 0);
        // Before the title's programs that read them.
        l.ResourceBarrier(&[barrier()]);
    }
    report(list, p);
    static RAN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = RAN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if n == 0 || n.is_power_of_two() {
        tracing::info!(times = n + 1, mode = inputs.mode, near = inputs.scene_b.is_some(), "dxr reflections: reflection rays traced");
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
                pixels = d[0], rays = d[1], traced = d[2], near_first = d[3], hit = d[4], hit_world = d[5],
                no_record = d[6], no_place = d[7], written = d[8], by_mode = ?[d[9], d[10], d[11]],
                alpha_through = d[12], alpha_taken = d[13], alpha_untested = d[14], behind_glass = d[15],
                "dxr reflections: what the pass did (about the last 10 s)"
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
        match crate::hlsl::dxc_compile_for("dxr reflections", super::SOURCE, "main", "cs_6_6") {
            Ok(code) => assert!(crate::hlsl::is_dxil(&code)),
            // No DXC on this machine (a bare runner): nothing to check.
            Err(e) => eprintln!("no DXC: {e}"),
        }
    }
}
