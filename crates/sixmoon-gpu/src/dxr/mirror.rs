//! The title's ray-tracing structures again, as the host's own (DXR): a
//! first step towards tracing rays with the card's own units
//! (`SIXMOON_DXR_MIRROR=1`, off by default).
//!
//! At each of the title's batched builds ([`super::batched`]) the elements are
//! read from title memory as the call is made. Where the title's list is
//! played on the host, the same structures are built there with
//! `BuildRaytracingAccelerationStructure`: a bottom level from the same
//! triangles (the vertex, index and transform buffers' host copies,
//! `crate::shadow`), a top level from the same instances, each pointing at
//! the host structure built for the bottom level the title named. The
//! title's own structures and its own builder are left as they are: nothing
//! reads the host's yet, and the log says every ten seconds how many were
//! built and what was left out.
//!
//! Left out: a bottom level whose buffers have no host copy or whose vertex
//! or index format the host's builder does not take, procedural boxes, and
//! instances of a bottom level the host has not built (the static world's
//! structures ship pre-built in the console's own form and are never built
//! by the title: [`summary`] counts them).

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use super::{BUILD_DESC_BYTES, BuildDesc, ELEMENT_BYTES, Element, Geometry, Inputs, geometries, qword, title_bytes};

/// Whether the structures are built again on the host (`SIXMOON_DXR_MIRROR=1`).
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| super::part("SIXMOON_DXR_MIRROR"))
}

/// One instance, as `D3D12_RAYTRACING_INSTANCE_DESC` has it (64 bytes): the
/// bottom level's address in its last eight.
const INSTANCE_BYTES: usize = 64;

/// A structure to build, read at the title's call.
enum Build {
    Bottom { dest: u64, flags: u32, geometries: Vec<Geometry> },
    Top { dest: u64, flags: u32, instances: Vec<u8> },
}

/// What was counted since the last summary line.
static COUNTS: [AtomicU64; 21] = [const { AtomicU64::new(0) }; 21];
const BOTTOM_BUILT: usize = 0;
const BOTTOM_LEFT: usize = 1;
const TOP_BUILT: usize = 2;
const TOP_LEFT: usize = 3;
const INSTANCES: usize = 4;
const INSTANCES_UNKNOWN: usize = 5;
const TRIANGLES: usize = 6;
const NOT_PLAYED: usize = 7;
/// Why a bottom level was left out.
const WHY_READ: usize = 8;
const WHY_BOXES: usize = 9;
const WHY_FORMAT: usize = 10;
const WHY_ALIGN: usize = 11;
const WHY_COPY: usize = 12;
const WHY_BUILD: usize = 13;
/// Not whole triangles, or indices past the copy (or indexed ones left out on request).
const WHY_RANGE: usize = 14;
/// Geometries in the console's own packed form (see `host_geometries`).
const WHY_PACKED: usize = 15;
/// Geometries in the console's packed form unpacked here.
const UNPACKED: usize = 16;
/// The title's structure copies cloned here, and those whose source the host has none of.
const COPIED: usize = 17;
const COPY_UNKNOWN: usize = 18;
/// Structures the title rehydrated.
const REHYDRATED: usize = 19;

/// Vertex and index formats left out, as (vertex << 16 | index), for the summary.
static FORMATS_LEFT: Mutex<Vec<u64>> = Mutex::new(Vec::new());

fn format_left(vertex: u32, index: u32, stride: u64) {
    let key = u64::from(vertex) << 32 | u64::from(index) << 16 | stride.min(0xffff);
    let mut seen = FORMATS_LEFT.lock().unwrap_or_else(|e| e.into_inner());
    if seen.len() < 16 && !seen.contains(&key) {
        seen.push(key);
    }
}


/// A host structure and its buffer.
struct Structure {
    buffer: ID3D12Resource,
    size: u64,
}

/// The host's structures by the title address they mirror, the scratch
/// memory their builds share, and the instance buffers of recent top levels.
#[derive(Default)]
struct Mirror {
    structures: HashMap<u64, Structure>,
    scratch: Option<(ID3D12Resource, u64)>,
    instances: std::collections::VecDeque<ID3D12Resource>,
    /// Arenas packed vertices were unpacked into, with when each was last used: one is used
    /// again only well after the card is done with it.
    arenas: std::collections::VecDeque<(u64, ID3D12Resource, u64)>,
    /// Buffers taken out of use, kept until no submission can still read them (ten seconds).
    retired: std::collections::VecDeque<(u64, ID3D12Resource)>,
    /// The newest top level built: what a host trace would read.
    latest_top: u64,
    /// Per top level (by the title address it mirrors): a buffer of one word per host
    /// instance, the instance's place in the title's list (the host leaves some out, so its
    /// instance indices are not the title's; the title's own traces record the title's).
    indices: HashMap<u64, ID3D12Resource>,
}

impl Mirror {
    /// An upload buffer a recorded build reads, kept while it may still run.
    fn keep(&mut self, upload: ID3D12Resource) {
        self.instances.push_back(upload);
        while self.instances.len() > 256 {
            if let Some(old) = self.instances.pop_front() {
                self.retire(old);
            }
        }
    }

    /// An arena of at least `size` bytes in unordered access, not used in the last three seconds.
    fn arena(&mut self, device: &ID3D12Device, size: u64) -> Option<ID3D12Resource> {
        let now = crate::host::now_ms();
        let found = self.arenas.iter().position(|(used, _, have)| now.saturating_sub(*used) > 3_000 && *have >= size);
        let buffer = match found.and_then(|i| self.arenas.remove(i)) {
            Some((_, buffer, have)) => {
                self.arenas.push_back((now, buffer.clone(), have));
                buffer
            }
            None => {
                let have = size.next_power_of_two().max(1 << 20);
                let buffer = card_buffer(device, have, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)?;
                self.arenas.push_back((now, buffer.clone(), have));
                buffer
            }
        };
        while self.arenas.len() > 64 {
            if let Some((_, old, _)) = self.arenas.pop_front() {
                self.retire(old);
            }
        }
        Some(buffer)
    }

    fn retire(&mut self, buffer: ID3D12Resource) {
        let now = crate::host::now_ms();
        self.retired.push_back((now, buffer));
        while self.retired.front().is_some_and(|(at, _)| now.saturating_sub(*at) > 10_000) {
            self.retired.pop_front();
        }
    }
}

// SAFETY: D3D12 objects are free-threaded; the map is changed under its lock.
unsafe impl Send for Mirror {}

static MIRROR: std::sync::LazyLock<Mutex<Mirror>> = std::sync::LazyLock::new(Mutex::default);

/// The host GPU address of the newest top level, if one was built.
pub fn latest_top() -> Option<u64> {
    let m = MIRROR.lock().unwrap_or_else(|e| e.into_inner());
    let at = m.latest_top;
    m.structures.get(&at).map(|s| {
        // SAFETY: a live buffer of ours.
        unsafe { s.buffer.GetGPUVirtualAddress() }
    })
}

/// The title addresses of the last top levels built (diagnostics).
pub fn recent_tops() -> Vec<u64> {
    RECENT_TOPS.lock().unwrap_or_else(|e| e.into_inner()).iter().copied().collect()
}

static RECENT_TOPS: Mutex<std::collections::VecDeque<u64>> = Mutex::new(std::collections::VecDeque::new());

/// Diagnostics: the instances of the last top levels built, by title address (the host's
/// instance order, each the title's bottom level and the 64 bytes given to the host).
static TOP_INSTANCES: std::sync::LazyLock<Mutex<HashMap<u64, (Vec<u8>, Vec<u64>)>>> = std::sync::LazyLock::new(Mutex::default);

fn note_top_instances(dest: u64, kept: &[u8], titles: &[u64]) {
    let mut all = TOP_INSTANCES.lock().unwrap_or_else(|e| e.into_inner());
    if all.len() > 16 && !all.contains_key(&dest) {
        all.clear();
    }
    all.insert(dest, (kept.to_vec(), titles.to_vec()));
}

/// Of top level `dest` as last built: instance `index`'s title bottom level and the transform
/// rows given to the host (diagnostics).
pub fn top_instance(dest: u64, index: usize) -> Option<(u64, [f32; 12], u32)> {
    let all = TOP_INSTANCES.lock().unwrap_or_else(|e| e.into_inner());
    let (kept, titles) = all.get(&dest)?;
    let bytes = kept.get(index * INSTANCE_BYTES..(index + 1) * INSTANCE_BYTES)?;
    let rows = std::array::from_fn(|k| f32::from_le_bytes([bytes[4 * k], bytes[4 * k + 1], bytes[4 * k + 2], bytes[4 * k + 3]]));
    Some((*titles.get(index)?, rows, u32::from_le_bytes([bytes[48], bytes[49], bytes[50], bytes[51]])))
}

/// Of top level `dest` as last built: the instances placed within `radius` of the origin (the
/// camera: the title's world is drawn relative to it), with their mask, scale and bottom level
/// (diagnostics).
pub fn instances_near(dest: u64, radius: f32) -> Vec<String> {
    let all = TOP_INSTANCES.lock().unwrap_or_else(|e| e.into_inner());
    let Some((kept, titles)) = all.get(&dest) else { return Vec::new() };
    let mut out = Vec::new();
    for (i, bytes) in kept.chunks_exact(INSTANCE_BYTES).enumerate() {
        let f = |k: usize| f32::from_le_bytes([bytes[4 * k], bytes[4 * k + 1], bytes[4 * k + 2], bytes[4 * k + 3]]);
        let (x, y, z) = (f(3), f(7), f(11));
        if (x * x + y * y + z * z).sqrt() < radius && out.len() < 40 {
            let scale = (f(0) * f(0) + f(4) * f(4) + f(8) * f(8)).sqrt();
            let mask = bytes[51];
            let title = titles.get(i).copied().unwrap_or(0);
            out.push(format!("#{i} at ({x:.1},{y:.1},{z:.1}) scale {scale:.2} mask {mask:#04x} bottom {title:#x} {}", bottom_kind(title).unwrap_or_default()));
        }
    }
    out
}

/// Of top level `dest` as last built: the instances whose id (the low 24 bits of their word 12)
/// is `id`, with their position, scale, mask and bottom level (diagnostics).
pub fn instance_by_id(dest: u64, id: u32) -> Vec<String> {
    let all = TOP_INSTANCES.lock().unwrap_or_else(|e| e.into_inner());
    let Some((kept, titles)) = all.get(&dest) else { return Vec::new() };
    let mut out = Vec::new();
    for (i, bytes) in kept.chunks_exact(INSTANCE_BYTES).enumerate() {
        let word = u32::from_le_bytes([bytes[48], bytes[49], bytes[50], bytes[51]]);
        if word & 0xff_ffff != id & 0xff_ffff || out.len() >= 3 {
            continue;
        }
        let f = |k: usize| f32::from_le_bytes([bytes[4 * k], bytes[4 * k + 1], bytes[4 * k + 2], bytes[4 * k + 3]]);
        let scale = [0, 1, 2].map(|c| (f(c) * f(c) + f(4 + c) * f(4 + c) + f(8 + c) * f(8 + c)).sqrt());
        let title = titles.get(i).copied().unwrap_or(0);
        out.push(format!("#{i} at ({:.1},{:.1},{:.1}) scales {:.2?} mask {:#04x} bottom {title:#x} {}", f(3), f(7), f(11), scale, word >> 24, bottom_kind(title).unwrap_or_default()));
    }
    out
}

static TAGS: std::sync::LazyLock<Mutex<Vec<(u64, String)>>> = std::sync::LazyLock::new(Mutex::default);

/// A 24-bit tag for title bottom level `title` as it is now (the depth check).
fn tag_bottom(title: u64) -> u32 {
    let kind = bottom_kind(title).unwrap_or_default();
    let mut tags = TAGS.lock().unwrap_or_else(|e| e.into_inner());
    if tags.len() >= 1 << 22 {
        tags.clear();
    }
    tags.push((title, kind));
    (tags.len() - 1) as u32
}

/// What a tag named: the title bottom level and its geometries then.
pub fn tagged(tag: u32) -> Option<(String, String)> {
    let tags = TAGS.lock().unwrap_or_else(|e| e.into_inner());
    tags.get(tag as usize).map(|(t, k)| (format!("{t:#x}"), k.clone()))
}

/// How a title bottom level was given to the host (diagnostics): its geometries' kinds.
pub fn bottom_kind(title: u64) -> Option<String> {
    BOTTOM_KINDS.lock().unwrap_or_else(|e| e.into_inner()).get(&title).cloned()
}

static BOTTOM_KINDS: std::sync::LazyLock<Mutex<HashMap<u64, String>>> = std::sync::LazyLock::new(Mutex::default);

/// The host GPU address and bytes of the title instance indices of top level `title`'s host
/// instances (one 32-bit word each, in the host's order), if it was built.
pub fn top_indices(title: u64) -> Option<(u64, u64)> {
    let m = MIRROR.lock().unwrap_or_else(|e| e.into_inner());
    m.indices.get(&title).map(|b| {
        // SAFETY: a live buffer of ours.
        unsafe { (b.GetGPUVirtualAddress(), b.GetDesc().Width) }
    })
}

/// The host GPU address of the structure mirroring title structure `title`, if one was built.
pub fn host_structure(title: u64) -> Option<u64> {
    let m = MIRROR.lock().unwrap_or_else(|e| e.into_inner());
    m.structures.get(&title).map(|s| {
        // SAFETY: a live buffer of ours.
        unsafe { s.buffer.GetGPUVirtualAddress() }
    })
}

/// The structures of the title's batched build of `n` elements at `descs`, read now; built on
/// the host where title list `list` is played.
pub(super) fn record(list: *mut std::ffi::c_void, n: u32, descs: u64) {
    let Some(bytes) = title_bytes(descs, ELEMENT_BYTES * (n as usize).min(4096)) else { return };
    let descs = bytes.chunks_exact(ELEMENT_BYTES).filter_map(|b| Element::parse(b).map(|e| e.desc));
    play(list, builds_of(descs));
}

/// What builds `descs` ask for, read now.
fn builds_of(descs: impl Iterator<Item = BuildDesc>) -> Vec<Build> {
    let mut builds = Vec::new();
    for desc in descs.filter(BuildDesc::plausible) {
        let (dest, inputs) = (desc.dest, desc.inputs);
        // ALLOW_UPDATE .. MINIMIZE_MEMORY: an update is built whole, the console's own bits left out.
        let flags = inputs.flags & 0x1f;
        if inputs.top {
            match top_instances(&inputs) {
                Some(instances) => builds.push(Build::Top { dest, flags, instances }),
                None => {
                    COUNTS[TOP_LEFT].fetch_add(1, Ordering::Relaxed);
                }
            }
        } else {
            match geometries(&inputs) {
                Some(geometries) => builds.push(Build::Bottom { dest, flags, geometries }),
                None => {
                    COUNTS[BOTTOM_LEFT].fetch_add(1, Ordering::Relaxed);
                    COUNTS[WHY_READ].fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }
    builds
}

/// `builds` recorded where title list `list` is played.
fn play(list: *mut std::ffi::c_void, builds: Vec<Build>) {
    if builds.is_empty() {
        return;
    }
    let played = crate::list::external(list.cast_const().cast(), Box::new(move |host| {
        // (When packed vertices were converted, the title's compute state is set again.)
        build_all(host, builds)
    }));
    if !played {
        COUNTS[NOT_PLAYED].fetch_add(1, Ordering::Relaxed);
    }
    summary();
}

/// The title's copy of structure `source` to `dest` (a compaction or a clone, `mode`): the host
/// structure of `source` cloned where `list` is played.
pub(super) fn copied(list: *mut std::ffi::c_void, dest: u64, source: u64, mode: u32) {
    if !on() || dest == source {
        return;
    }
    static NOTED: AtomicU64 = AtomicU64::new(0);
    if NOTED.fetch_add(1, Ordering::Relaxed) < 8 {
        tracing::info!(dest = format_args!("{dest:#x}"), source = format_args!("{source:#x}"), mode, "dxr mirror: the title copies a structure");
    }
    let played = crate::list::external(list.cast_const().cast(), Box::new(move |host| {
        copy_one(host, dest, source);
        false
    }));
    if !played {
        COUNTS[NOT_PLAYED].fetch_add(1, Ordering::Relaxed);
    }
}

fn copy_one(host: &crate::host::HostList, dest: u64, source: u64) {
    let Some(h) = crate::host::host() else { return };
    let (Ok(device), Ok(list)) = (h.device.cast::<ID3D12Device>(), host.list.cast::<ID3D12GraphicsCommandList4>()) else {
        return;
    };
    let mut m = MIRROR.lock().unwrap_or_else(|e| e.into_inner());
    let Some((from, size)) = m.structures.get(&source).map(|s| {
        // SAFETY: a live buffer of ours.
        (unsafe { s.buffer.GetGPUVirtualAddress() }, s.size)
    }) else {
        COUNTS[COPY_UNKNOWN].fetch_add(1, Ordering::Relaxed);
        return;
    };
    let Some(to) = structure(&mut m, &device, dest, size) else { return };
    uav_barrier(&list);
    // SAFETY: an open list; both structures are ours and live, the destination at least as big.
    unsafe { list.CopyRaytracingAccelerationStructure(to, from, D3D12_RAYTRACING_ACCELERATION_STRUCTURE_COPY_MODE_CLONE) };
    uav_barrier(&list);
    COUNTS[COPIED].fetch_add(1, Ordering::Relaxed);
}

/// The title's rehydration of `n` structures it ships pre-built (`descs`, plain build descs,
/// and `sizes`): for now logged, and built like any other where the descs read as geometry.
pub(super) fn rehydrated(list: *mut std::ffi::c_void, n: u32, descs: u64, sizes: u64) {
    if !on() {
        return;
    }
    COUNTS[REHYDRATED].fetch_add(u64::from(n), Ordering::Relaxed);
    let Some(bytes) = title_bytes(descs, BUILD_DESC_BYTES * (n as usize).min(4096)) else { return };
    let sizes = title_bytes(sizes, 8 * (n as usize).min(4096));
    static NOTED: AtomicU64 = AtomicU64::new(0);
    for (k, b) in bytes.chunks_exact(BUILD_DESC_BYTES).enumerate() {
        if NOTED.fetch_add(1, Ordering::Relaxed) >= 24 {
            break;
        }
        let Some(d) = BuildDesc::parse(b) else { continue };
        let first = if d.inputs.top { None } else { geometries(&d.inputs).and_then(|g| g.first().copied()) };
        tracing::info!(
            k,
            n,
            dest = format_args!("{:#x}", d.dest),
            top = d.inputs.top,
            flags = format_args!("{:#x}", d.inputs.flags),
            count = d.inputs.count,
            pointers = d.inputs.pointers,
            descs = format_args!("{:#x}", d.inputs.descs),
            source = format_args!("{:#x}", d.source),
            scratch = format_args!("{:#x}", d.scratch),
            size = sizes.as_ref().map(|s| qword(s, 8 * k)),
            plausible = d.plausible(),
            first_geometry = ?first,
            "dxr mirror: the title rehydrates a structure"
        );
    }
    note_rehydrated_geometry(&bytes);
    play(list, builds_of(bytes.chunks_exact(BUILD_DESC_BYTES).filter_map(BuildDesc::parse)));
}

/// Diagnostics: of the first rehydrated geometries with packed vertices, the 32 bytes ahead of
/// the vertices, the geometry's transform and the first vertices, from title memory (the static
/// world's come from the disk: the processor's copy is the data).
fn note_rehydrated_geometry(bytes: &[u8]) {
    static NOTED: AtomicU64 = AtomicU64::new(0);
    for d in bytes.chunks_exact(BUILD_DESC_BYTES).filter_map(BuildDesc::parse) {
        let Some(geometries) = geometries(&d.inputs) else { continue };
        for g in geometries {
            let Geometry::Triangles { transform, vertex_buffer, vertex_stride, vertex_format, vertices, indices, index_buffer, .. } = g else { continue };
            if vertex_stride != 8 || NOTED.load(Ordering::Relaxed) >= 60 {
                continue;
            }
            let n = NOTED.fetch_add(1, Ordering::Relaxed);
            #[cfg(not(feature = "diagnostics"))]
            let _ = (indices, index_buffer);
            // With the dump folder: the index blob and the vertices with their header, for study.
            #[cfg(feature = "diagnostics")]
            if let Some(dir) = dump_dir() {
                let mode = title_bytes(vertex_buffer.wrapping_sub(20), 4).map_or(9, |b| b[0]);
                if let (Some(ib), Some(vb)) = (title_bytes(index_buffer, 12 + 16 * 64 + 4 * indices as usize / 3 + 2 * vertices as usize + 64).or_else(|| title_bytes(index_buffer, 2 * indices as usize)), title_bytes(vertex_buffer.wrapping_sub(32), 32 + 8 * vertices as usize)) {
                    let _ = std::fs::write(dir.join(format!("static-{n:02}-m{mode}-index.bin")), ib);
                    let _ = std::fs::write(dir.join(format!("static-{n:02}-m{mode}-vertex.bin")), vb);
                    let _ = std::fs::write(dir.join(format!("static-{n:02}-m{mode}.txt")), format!("indices={indices} vertices={vertices} transform={transform:#x}
"));
                }
            }
            if n >= 12 {
                continue;
            }
            let floats = |at: u64, n: usize| {
                title_bytes(at, 4 * n).map(|b| b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect::<Vec<_>>())
            };
            let words = |at: u64, n: usize| title_bytes(at, 4 * n).map(|b| b.chunks_exact(4).map(|c| format!("{:08x}", u32::from_le_bytes([c[0], c[1], c[2], c[3]]))).collect::<Vec<_>>());
            tracing::info!(
                vertex_buffer = format_args!("{vertex_buffer:#x}"),
                vertex_format,
                vertices,
                header = ?floats(vertex_buffer.wrapping_sub(32), 8),
                header_words = ?words(vertex_buffer.wrapping_sub(32), 8),
                transform = ?(transform != 0).then(|| floats(transform, 12)).flatten(),
                first = ?words(vertex_buffer, 4),
                "dxr mirror: a rehydrated geometry's packed vertices"
            );
        }
    }
}

fn top_instances(inputs: &Inputs) -> Option<Vec<u8>> {
    let n = inputs.count as usize;
    if n == 0 || n > 1 << 16 {
        return None;
    }
    if inputs.pointers {
        let pointers = title_bytes(inputs.descs, 8 * n)?;
        let mut all = Vec::with_capacity(n * INSTANCE_BYTES);
        for k in 0..n {
            all.extend_from_slice(&title_bytes(qword(&pointers, 8 * k), INSTANCE_BYTES)?);
        }
        Some(all)
    } else {
        title_bytes(inputs.descs, n * INSTANCE_BYTES)
    }
}

/// Vertex formats the host's builder takes.
fn vertex_format_ok(format: u32) -> bool {
    [
        DXGI_FORMAT_R32G32B32_FLOAT,
        DXGI_FORMAT_R32G32_FLOAT,
        DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R16G16_FLOAT,
        DXGI_FORMAT_R16G16B16A16_SNORM,
        DXGI_FORMAT_R16G16_SNORM,
    ]
    .iter()
    .any(|f| f.0 as u32 == format)
}

/// Bytes of one vertex of `format`, as far as the host reads one.
fn vertex_bytes(format: u32) -> u64 {
    match DXGI_FORMAT(format as i32) {
        DXGI_FORMAT_R32G32B32_FLOAT => 12,
        DXGI_FORMAT_R32G32_FLOAT | DXGI_FORMAT_R16G16B16A16_FLOAT | DXGI_FORMAT_R16G16B16A16_SNORM => 8,
        _ => 4,
    }
}

/// The title names its 16- and 32-bit indices by their typeless formats: the same data.
fn uint_index(format: u32) -> u32 {
    match DXGI_FORMAT(format as i32) {
        DXGI_FORMAT_R16_TYPELESS => DXGI_FORMAT_R16_UINT.0 as u32,
        DXGI_FORMAT_R32_TYPELESS => DXGI_FORMAT_R32_UINT.0 as u32,
        _ => format,
    }
}

/// `SIXMOON_DXR_MIRROR_INDEXED=0`: bottom levels with an index buffer are left out (on by default;
/// to tell apart what hangs the card).
fn indexed() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SIXMOON_DXR_MIRROR_INDEXED").is_none_or(|v| v != "0"))
}

/// The highest of `count` indices of `format` at title address `at`, read from title memory
/// (where the title's processor wrote them; indices a title shader writes would be missed).
fn most_index(at: u64, format: u32, count: u32) -> Option<u32> {
    let wide = match uint_index(format) {
        f if f == DXGI_FORMAT_R16_UINT.0 as u32 => false,
        f if f == DXGI_FORMAT_R32_UINT.0 as u32 => true,
        _ => return None,
    };
    let len = count as usize * if wide { 4 } else { 2 };
    if at == 0 || !crate::texture::committed(at as *const u8, len) {
        return None;
    }
    // SAFETY: committed title memory, read while the host list is being made.
    let bytes = unsafe { std::slice::from_raw_parts(at as *const u8, len) };
    Some(if wide {
        bytes.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).max().unwrap_or(0)
    } else {
        bytes.chunks_exact(2).map(|c| u32::from(u16::from_le_bytes([c[0], c[1]]))).max().unwrap_or(0)
    })
}

/// `SIXMOON_DXR_PACKED_DUMP=<folder outside the repository>`: the first packed geometries'
/// descs, index and vertex memory written there for study (diagnostics builds only; game
/// data, never for the repository).
#[cfg(feature = "diagnostics")]
static DUMP_DIR: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();

/// `SIXMOON_DXR_PACKED_DUMP`'s folder, made; never one inside this repository (the asset policy).
#[cfg(feature = "diagnostics")]
fn dump_dir() -> Option<&'static std::path::PathBuf> {
    DUMP_DIR
        .get_or_init(|| {
            let dir = std::path::PathBuf::from(std::env::var_os("SIXMOON_DXR_PACKED_DUMP")?);
            std::fs::create_dir_all(&dir).ok()?;
            let repo = std::fs::canonicalize(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).ok()?;
            if std::fs::canonicalize(&dir).ok()?.starts_with(&repo) {
                return None;
            }
            Some(dir)
        })
        .as_ref()
}

/// Read backs of sampled vertex buffers' host copies, written out once the card is surely done.
#[cfg(feature = "diagnostics")]
struct Pending(u64, usize, ID3D12Resource, usize);
// SAFETY: D3D12 objects are free-threaded.
#[cfg(feature = "diagnostics")]
unsafe impl Send for Pending {}
#[cfg(feature = "diagnostics")]
static PENDING: Mutex<Vec<Pending>> = Mutex::new(Vec::new());

/// With the dump: the vertex buffer's host copy as the card has it when the build runs,
/// copied into a read back on `host`'s list.
#[cfg(feature = "diagnostics")]
fn read_vertices(host: &crate::host::HostList, n: usize, vertex_buffer: u64, len: u64) {
    let (Some(h), Some(shadow)) = (crate::host::host(), crate::shadow::find_any(vertex_buffer, len)) else { return };
    // With 4 KiB before and after where the copy has them (what else the title keeps there).
    let (start, _) = shadow.span();
    let before = (vertex_buffer - start).min(4096);
    let len = before + len + shadow.left(vertex_buffer).saturating_sub(len).min(4096);
    let Some(back) = h.read_back_buffer(len) else { return };
    // SAFETY: live buffers; the copy's buffer holds `len` bytes from `before` ahead of this address.
    unsafe {
        let offset = shadow.gpu(vertex_buffer) - shadow.buffer.GetGPUVirtualAddress() - before;
        host.list.CopyBufferRegion(&back, 0, &shadow.buffer, offset, len);
    }
    let _ = std::fs::write(
        DUMP_DIR.get().and_then(Option::as_ref).map(|d| d.join(format!("packed-{n:02}-vertex-card.txt"))).unwrap_or_default(),
        format!("before={before} len={len} span_start={start:#x} vertex_buffer={vertex_buffer:#x}
"),
    );
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).push(Pending(crate::host::now_ms(), n, back, len as usize));
}

/// Read backs older than five seconds written out.
#[cfg(feature = "diagnostics")]
fn flush_read_backs() {
    let Some(Some(dir)) = DUMP_DIR.get() else { return };
    let now = crate::host::now_ms();
    let ready: Vec<Pending> = {
        let mut all = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        let (ready, wait) = std::mem::take(&mut *all).into_iter().partition(|p| now.saturating_sub(p.0) > 5_000);
        *all = wait;
        ready
    };
    for Pending(_, n, back, len) in ready {
        let mut at = std::ptr::null_mut();
        // SAFETY: a read back the card finished writing seconds ago; mapped and read whole.
        unsafe {
            if back.Map(0, Some(&D3D12_RANGE { Begin: 0, End: len }), Some(&mut at)).is_ok() && !at.is_null() {
                let bytes = std::slice::from_raw_parts(at as *const u8, len);
                let _ = std::fs::write(dir.join(format!("packed-{n:02}-vertex-card.bin")), bytes);
                back.Unmap(0, None);
            }
        }
    }
}

#[cfg(not(feature = "diagnostics"))]
fn read_vertices(_: &crate::host::HostList, _: usize, _: u64, _: u64) {}

#[cfg(not(feature = "diagnostics"))]
fn flush_read_backs() {}

#[cfg(feature = "diagnostics")]
fn dump_packed(g: &Geometry, vertex_len: u64) -> Option<usize> {
    static DONE: Mutex<Vec<u64>> = Mutex::new(Vec::new());
    let dir = dump_dir()?;
    let Geometry::Triangles { flags, transform, index_format, vertex_format, indices, vertices, index_buffer, vertex_buffer, vertex_stride } = *g else {
        return None;
    };
    let n = {
        let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
        if done.len() >= 48 || done.contains(&index_buffer) {
            return None;
        }
        done.push(index_buffer);
        done.len()
    };
    // The index memory with some after it (the packed data may run past the count's bytes).
    let read = |at: u64, len: u64| {
        let mut len = len as usize;
        while len > 0 && !crate::texture::committed(at as *const u8, len) {
            len /= 2;
        }
        title_bytes(at, len).unwrap_or_default()
    };
    let index = read(index_buffer, u64::from(indices) * 2 + 65536);
    let vertex = read(vertex_buffer, vertex_len + 65536);
    let _ = std::fs::write(dir.join(format!("packed-{n:02}-index.bin")), &index);
    let _ = std::fs::write(dir.join(format!("packed-{n:02}-vertex.bin")), &vertex);
    let _ = std::fs::write(
        dir.join(format!("packed-{n:02}.txt")),
        format!(
            "flags={flags:#x} transform={transform:#x} index_format={index_format} vertex_format={vertex_format} indices={indices} vertices={vertices} index_buffer={index_buffer:#x} vertex_buffer={vertex_buffer:#x} vertex_stride={vertex_stride} index_bytes_read={} vertex_bytes_read={} vertex_len={vertex_len}\n",
            index.len(),
            vertex.len()
        ),
    );
    Some(n)
}

#[cfg(not(feature = "diagnostics"))]
fn dump_packed(_: &Geometry, _: u64) -> Option<usize> {
    None
}

thread_local! {
    /// Whether the last bottom level `host_geometries` turned down was in the packed form.
    static LAST_PACKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Title structures left out for being packed (diagnostics: their instances' transforms are
/// logged, to find the packed positions' scale).
#[cfg(feature = "diagnostics")]
static PACKED_DESTS: std::sync::LazyLock<Mutex<std::collections::HashSet<u64>>> = std::sync::LazyLock::new(Mutex::default);

#[cfg(feature = "diagnostics")]
fn note_packed_dest(dest: u64) {
    let mut all = PACKED_DESTS.lock().unwrap_or_else(|e| e.into_inner());
    if all.len() < 1 << 16 {
        all.insert(dest);
    }
}

/// The first instances of each kind (built here, packed, neither) logged with their transform.
#[cfg(feature = "diagnostics")]
fn note_instance(instance: &[u8], built: bool, title: u64) {
    static NOTED: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
    let packed = !built && PACKED_DESTS.lock().unwrap_or_else(|e| e.into_inner()).contains(&title);
    let kind = if built { 0 } else if packed { 1 } else { 2 };
    if NOTED[kind].fetch_add(1, Ordering::Relaxed) >= 12 {
        return;
    }
    let f = |k: usize| f32::from_le_bytes([instance[4 * k], instance[4 * k + 1], instance[4 * k + 2], instance[4 * k + 3]]);
    let row = |r: usize| [f(4 * r), f(4 * r + 1), f(4 * r + 2), f(4 * r + 3)];
    let scale = |c: usize| (f(c).powi(2) + f(4 + c).powi(2) + f(8 + c).powi(2)).sqrt();
    tracing::info!(
        kind = ["built here", "packed", "unknown"][kind],
        title = format_args!("{title:#x}"),
        column_scales = ?[scale(0), scale(1), scale(2)],
        rows = ?[row(0), row(1), row(2)],
        id_mask = format_args!("{:#010x}", u32::from_le_bytes([instance[48], instance[49], instance[50], instance[51]])),
        contribution_flags = format_args!("{:#010x}", u32::from_le_bytes([instance[52], instance[53], instance[54], instance[55]])),
        "dxr mirror: an instance"
    );
}

#[cfg(not(feature = "diagnostics"))]
fn note_packed_dest(_: u64) {}

#[cfg(not(feature = "diagnostics"))]
fn note_instance(_: &[u8], _: bool, _: u64) {}

/// The host copy of title buffer `[address, address + len)`, made current on `host`'s list,
/// and the host address of `address`.
fn host_address(host: &crate::host::HostList, address: u64, len: u64) -> Option<u64> {
    if address == 0 || len == 0 {
        return None;
    }
    let shadow = crate::shadow::find_any(address, len)?;
    if shadow.left(address) < len {
        return None;
    }
    shadow.refresh(host, address, len);
    Some(shadow.gpu(address))
}

/// Where a geometry desc's buffers are to be filled in once the batch's own buffers exist:
/// unpacked indices at an offset of the batch's index upload, unpacked vertices at an offset of
/// its vertex arena.
#[derive(Clone, Copy, Default)]
struct Fix {
    index: Option<u64>,
    vertex: Option<u64>,
}

/// What a batch of builds unpacks: the indices (16-bit, uploaded together) and the vertex
/// conversions the card runs (the packed header's host address, the vertex count, the arena
/// offset), with the arena's size.
#[derive(Default)]
struct Packing {
    indices: Vec<u8>,
    conversions: Vec<(u64, u32, u64)>,
    arena: u64,
}

type HostDescs = (Vec<D3D12_RAYTRACING_GEOMETRY_DESC>, Vec<Fix>, u64);

fn left(why: usize) -> Option<HostDescs> {
    COUNTS[why].fetch_add(1, Ordering::Relaxed);
    None
}

/// A bottom level's geometry descs with host addresses (those still to come from the batch's own
/// buffers named in the fixes) and its triangle count, or `None` if one cannot be built.
fn host_geometries(host: &crate::host::HostList, geometries: &[Geometry], packing: &mut Packing) -> Option<HostDescs> {
    let mut out = Vec::with_capacity(geometries.len());
    let mut fixes = Vec::with_capacity(geometries.len());
    let mut triangles = 0u64;
    for g in geometries {
        let Geometry::Triangles { flags, transform, index_format, vertex_format, indices, vertices, index_buffer, vertex_buffer, vertex_stride } = *g
        else {
            return left(WHY_BOXES);
        };
        // The stride's bit 15 is a flag of the console's, not part of it (measured 1 December
        // 2026: a building's geometry gave 32776 for the 8 of the packed vertices it shares with
        // the geometry before it; read as a stride, its triangles ran for kilometres and most
        // camera rays met one of them within a metre).
        let vertex_stride = vertex_stride & 0x7fff;
        let mut fix = Fix::default();
        // Triangles in the console's packed form (`unpack_indices`), read first: their vertices
        // are packed too.
        let early = (uint_index(index_format) == DXGI_FORMAT_R16_UINT.0 as u32 && indices > 0 && indices.is_multiple_of(3) && indexed())
            .then(|| unpack_indices(index_buffer, indices, vertices))
            .flatten();
        // Positions packed in eight bytes (`UNPACK_VERTICES`): converted on the card into the
        // arena, three floats each. Named R32G32_FLOAT, or, beside packed triangles, any format
        // of eight bytes (measured 1 December 2026: a car's part had two geometries of packed
        // triangles over the same packed vertices, one of them naming another 8-byte format;
        // read as that, its triangles ran for kilometres and every camera ray met them).
        let packed_vertices = vertex_stride == 8 && (vertex_format == DXGI_FORMAT_R32G32_FLOAT.0 as u32 || early.is_some());
        if packed_vertices && vertex_format != DXGI_FORMAT_R32G32_FLOAT.0 as u32 {
            note_packed_format(vertex_format);
        }
        if !vertex_format_ok(vertex_format) || vertices == 0 || vertex_stride == 0 {
            format_left(vertex_format, index_format, vertex_stride);
            return left(WHY_FORMAT);
        }
        // The host's builder wants each buffer aligned to its parts: a vertex's components, an
        // index, 16 bytes for the transform.
        let component = if vertex_bytes(vertex_format) == 12 || vertex_format == DXGI_FORMAT_R32G32_FLOAT.0 as u32 { 4 } else { 2 };
        if !vertex_buffer.is_multiple_of(component) || !vertex_stride.is_multiple_of(component) || (transform != 0 && !transform.is_multiple_of(16)) {
            return left(WHY_ALIGN);
        }
        let vertex_len = u64::from(vertices - 1) * vertex_stride + vertex_bytes(vertex_format);
        let (vb, vertex_desc_format, stride) = if packed_vertices {
            // The header (origin and scale) is the 32 bytes ahead of the vertices.
            let Some(header) = host_address(host, vertex_buffer - PACKED_HEADER, PACKED_HEADER + vertex_len) else { return left(WHY_COPY) };
            let at = packing.arena;
            packing.conversions.push((header, vertices, at));
            packing.arena = (at + u64::from(vertices) * 12).next_multiple_of(256);
            fix.vertex = Some(at);
            (0, DXGI_FORMAT_R32G32B32_FLOAT, 12)
        } else {
            let Some(vb) = host_address(host, vertex_buffer, vertex_len) else { return left(WHY_COPY) };
            if !vb.is_multiple_of(component) {
                return left(WHY_ALIGN);
            }
            (vb, DXGI_FORMAT(vertex_format as i32), vertex_stride)
        };
        let index = |bytes: u64| host_address(host, index_buffer, u64::from(indices) * bytes);
        let index_format = uint_index(index_format);
        if index_format != 0 && !indexed() {
            return left(WHY_RANGE);
        }
        // Whole triangles only, and no index past the vertices the host was given: the host's
        // builder reads where an index points, and past the copy that is a fault that takes the
        // whole device down (measured 1 December 2026: the first run with indexed bottom levels
        // hung the card within seconds).
        let mut unpacked = None;
        if index_format == 0 {
            if !vertices.is_multiple_of(3) {
                return left(WHY_RANGE);
            }
        } else {
            if indices == 0 || !indices.is_multiple_of(3) {
                return left(WHY_RANGE);
            }
            unpacked = early;
            if unpacked.is_none() {
                let Some(most) = most_index(index_buffer, index_format, indices) else { return left(WHY_RANGE) };
                if most >= vertices {
                    if let Some(n) = dump_packed(g, vertex_len) {
                        read_vertices(host, n, vertex_buffer, vertex_len);
                    }
                    LAST_PACKED.with(|p| p.set(true));
                    return left(WHY_PACKED);
                }
            }
        }
        let (ib, ib_format, count) = match (index_format, unpacked) {
            (0, _) => (0, DXGI_FORMAT_UNKNOWN, u64::from(vertices)),
            (_, Some(list)) => {
                let at = packing.indices.len() as u64;
                packing.indices.extend(list.iter().flat_map(|i| i.to_le_bytes()));
                packing.indices.resize(packing.indices.len().next_multiple_of(16), 0);
                fix.index = Some(at);
                COUNTS[UNPACKED].fetch_add(1, Ordering::Relaxed);
                (0, DXGI_FORMAT_R16_UINT, u64::from(indices))
            }
            (f, None) if f == DXGI_FORMAT_R16_UINT.0 as u32 => match index(2) {
                Some(at) => (at, DXGI_FORMAT_R16_UINT, u64::from(indices)),
                None => return left(WHY_COPY),
            },
            (f, None) if f == DXGI_FORMAT_R32_UINT.0 as u32 => match index(4) {
                Some(at) => (at, DXGI_FORMAT_R32_UINT, u64::from(indices)),
                None => return left(WHY_COPY),
            },
            _ => {
                format_left(vertex_format, index_format, vertex_stride);
                return left(WHY_FORMAT);
            }
        };
        if (ib_format == DXGI_FORMAT_R16_UINT && !ib.is_multiple_of(2)) || (ib_format == DXGI_FORMAT_R32_UINT && !ib.is_multiple_of(4)) {
            return left(WHY_ALIGN);
        }
        let tf = if transform == 0 {
            0
        } else {
            match host_address(host, transform, 48) {
                Some(at) => at,
                None => return left(WHY_COPY),
            }
        };
        if !tf.is_multiple_of(16) {
            return left(WHY_ALIGN);
        }
        triangles += count / 3;
        fixes.push(fix);
        out.push(D3D12_RAYTRACING_GEOMETRY_DESC {
            Type: D3D12_RAYTRACING_GEOMETRY_TYPE_TRIANGLES,
            Flags: D3D12_RAYTRACING_GEOMETRY_FLAGS((flags & 3) as i32),
            Anonymous: D3D12_RAYTRACING_GEOMETRY_DESC_0 {
                Triangles: D3D12_RAYTRACING_GEOMETRY_TRIANGLES_DESC {
                    Transform3x4: tf,
                    IndexFormat: ib_format,
                    VertexFormat: vertex_desc_format,
                    IndexCount: if index_format == 0 { 0 } else { indices },
                    VertexCount: vertices,
                    IndexBuffer: ib,
                    VertexBuffer: D3D12_GPU_VIRTUAL_ADDRESS_AND_STRIDE { StartAddress: vb, StrideInBytes: stride },
                },
            },
        });
    }
    Some((out, fixes, triangles))
}

/// The other vertex formats packed vertices came named as, logged once each.
fn note_packed_format(format: u32) {
    static SEEN: Mutex<Vec<u32>> = Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if !seen.contains(&format) && seen.len() < 16 {
        seen.push(format);
        tracing::info!(format, "dxr mirror: packed vertices named by another format, unpacked all the same");
    }
}

/// Bytes of a packed vertex buffer's header, just ahead of its vertices: the origin (three
/// floats and a dword) and the scale (three floats and a dword) of the positions.
const PACKED_HEADER: u64 = 32;

/// The card's conversion of packed positions (measured 1 December 2026 on 30 geometries read
/// back from the card: the eight bytes of a vertex hold x in bits 8..32, y in bits 0..8 (low)
/// and 32..48 (high), z in bits 48..64, all unsigned; position = origin + value * scale, the
/// origin being the geometry's lowest corner; every decoded part came out the size of a car's
/// body, door or wheel, with edges of 10 to 40 cm). One thread a vertex.
const UNPACK_VERTICES: &str = r#"
#define RS "RootConstants(num32BitConstants=1, b0), SRV(t0), UAV(u0)"
cbuffer Count : register(b0) { uint count; };
ByteAddressBuffer packed : register(t0);
RWByteAddressBuffer unpacked : register(u0);
[RootSignature(RS)]
[numthreads(64, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= count) return;
    float3 origin = asfloat(packed.Load3(0));
    float3 scale = asfloat(packed.Load3(16));
    uint2 q = packed.Load2(32 + id.x * 8);
    uint3 v = uint3(q.x >> 8, (q.x & 0xff) | ((q.y & 0xffff) << 8), q.y >> 16);
    unpacked.Store3(id.x * 12, asuint(origin + float3(v) * scale));
}
"#;

/// The conversion's root signature and pipeline, made once (`None` if no compiler took it).
fn unpacker(device: &ID3D12Device) -> Option<&'static (ID3D12RootSignature, ID3D12PipelineState)> {
    struct Made(Option<(ID3D12RootSignature, ID3D12PipelineState)>);
    // SAFETY: D3D12 objects are free-threaded.
    unsafe impl Send for Made {}
    // SAFETY: as above; only read after it is made.
    unsafe impl Sync for Made {}
    static MADE: std::sync::OnceLock<Made> = std::sync::OnceLock::new();
    MADE.get_or_init(|| {
        let made = (|| {
            let code = crate::hlsl::compile_compute("dxr unpack", UNPACK_VERTICES).inspect_err(|e| tracing::warn!(error = %e, "dxr mirror: the vertex unpacking shader did not compile")).ok()?;
            // SAFETY: the code's own bytes; the root signature is inside the shader.
            unsafe {
                let root: ID3D12RootSignature = device.CreateRootSignature(0, &code).ok()?;
                let pso = device
                    .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                        pRootSignature: std::mem::transmute_copy(&root),
                        CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                        ..Default::default()
                    })
                    .ok()?;
                Some((root, pso))
            }
        })();
        Made(made)
    })
    .0
    .as_ref()
}

/// The 16-bit indices of the console's packed triangles at title address `at` (`indices` of
/// them, into `vertices` vertices), or `None` if the memory there is not that form (measured
/// 1 December 2026, all of 31,441 triangles in 48 geometries in range): three dwords (the low
/// half of the first the block count, its top bit set; the triangle count; the count of block
/// vertex slots), then per block 16 bytes (a float, the block's first triangle in the high half
/// and first vertex slot in the low half of a dword, two more dwords), then a dword per triangle
/// (three 7-bit corners in the block's slots and the block's number from bit 21 up), then a
/// 16-bit vertex number per slot.
fn unpack_indices(at: u64, indices: u32, vertices: u32) -> Option<Vec<u16>> {
    let head = title_bytes(at, 12)?;
    let word = |b: &[u8], i: usize| u32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
    let (first, triangles, slots) = (word(&head, 0), word(&head, 1), word(&head, 2));
    let blocks = (first & 0xffff) as usize;
    if first & 0x8000_0000 == 0 || u64::from(triangles) * 3 != u64::from(indices) || blocks == 0 || blocks > triangles as usize || slots == 0 || slots > 1 << 20 {
        return None;
    }
    let (triangles, slots) = (triangles as usize, slots as usize);
    let len = 12 + 16 * blocks + 4 * triangles + 2 * slots;
    let bytes = title_bytes(at, len)?;
    let starts: Vec<(usize, usize)> = (0..blocks)
        .map(|k| {
            let w = word(&bytes, 3 + 4 * k + 1);
            ((w >> 16) as usize, (w & 0xffff) as usize)
        })
        .chain(std::iter::once((triangles, slots)))
        .collect();
    if starts.windows(2).any(|p| p[1].0 < p[0].0 || p[1].1 < p[0].1) || starts[0] != (0, 0) {
        return None;
    }
    let tris = 12 + 16 * blocks;
    let slot = |i: usize| u16::from_le_bytes([bytes[tris + 4 * triangles + 2 * i], bytes[tris + 4 * triangles + 2 * i + 1]]);
    let mut out = Vec::with_capacity(3 * triangles);
    for k in 0..blocks {
        let ((t0, v0), (t1, v1)) = (starts[k], starts[k + 1]);
        for t in t0..t1 {
            let w = word(&bytes[tris..], t);
            if (w >> 21) as usize != k {
                return None;
            }
            for corner in [w & 0x7f, (w >> 7) & 0x7f, (w >> 14) & 0x7f] {
                let corner = corner as usize;
                if v0 + corner >= v1 {
                    return None;
                }
                let n = slot(v0 + corner);
                if u32::from(n) >= vertices {
                    return None;
                }
                out.push(n);
            }
        }
    }
    Some(out)
}

fn uav_barrier(list: &ID3D12GraphicsCommandList4) {
    let barrier = D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_UAV,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 { UAV: std::mem::ManuallyDrop::new(D3D12_RESOURCE_UAV_BARRIER { pResource: std::mem::ManuallyDrop::new(None) }) },
    };
    // SAFETY: an open list; a barrier on every UAV access.
    unsafe { list.ResourceBarrier(&[barrier]) };
}

/// A buffer on the card of `size` bytes in `state`, unordered access allowed.
fn card_buffer(device: &ID3D12Device, size: u64, state: D3D12_RESOURCE_STATES) -> Option<ID3D12Resource> {
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: size.max(256),
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: plain creation of a buffer.
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made).ok()? };
    made
}

/// The host structure mirroring title address `dest`, at least `size` bytes.
fn structure(m: &mut Mirror, device: &ID3D12Device, dest: u64, size: u64) -> Option<u64> {
    if m.structures.get(&dest).is_none_or(|s| s.size < size) {
        let buffer = card_buffer(device, size, D3D12_RESOURCE_STATE_RAYTRACING_ACCELERATION_STRUCTURE)?;
        // (The old one may still be read by work in flight: it is kept a while.)
        if let Some(old) = m.structures.insert(dest, Structure { buffer, size }) {
            m.retire(old.buffer);
        }
    }
    // SAFETY: a live buffer of ours.
    m.structures.get(&dest).map(|s| unsafe { s.buffer.GetGPUVirtualAddress() })
}

fn scratch(m: &mut Mirror, device: &ID3D12Device, size: u64) -> Option<u64> {
    if m.scratch.as_ref().is_none_or(|(_, have)| *have < size) {
        let buffer = card_buffer(device, size.next_power_of_two(), D3D12_RESOURCE_STATE_UNORDERED_ACCESS)?;
        if let Some((old, _)) = m.scratch.replace((buffer, size.next_power_of_two())) {
            m.retire(old);
        }
    }
    // SAFETY: a live buffer of ours.
    m.scratch.as_ref().map(|(b, _)| unsafe { b.GetGPUVirtualAddress() })
}

/// Records the builds on `host`'s list: bottom levels first, then top levels. True if the
/// compute state the title set was changed (packed vertices were converted).
fn build_all(host: &crate::host::HostList, builds: Vec<Build>) -> bool {
    let Some(h) = crate::host::host() else { return false };
    let (Ok(device), Ok(list)) = (h.device.cast::<ID3D12Device5>(), host.list.cast::<ID3D12GraphicsCommandList4>()) else {
        return false;
    };
    let mut m = MIRROR.lock().unwrap_or_else(|e| e.into_inner());
    let (bottoms, tops): (Vec<_>, Vec<_>) = builds.into_iter().partition(|b| matches!(b, Build::Bottom { .. }));
    // First every bottom level's descs, with what the batch unpacks gathered.
    let mut packing = Packing::default();
    let mut ready = Vec::with_capacity(bottoms.len());
    for b in bottoms {
        let Build::Bottom { dest, flags, geometries } = b else { continue };
        LAST_PACKED.with(|p| p.set(false));
        match host_geometries(host, &geometries, &mut packing) {
            Some(made) => ready.push((dest, flags, made)),
            None => {
                COUNTS[BOTTOM_LEFT].fetch_add(1, Ordering::Relaxed);
                if LAST_PACKED.with(std::cell::Cell::get) {
                    note_packed_dest(dest);
                }
            }
        }
    }
    // The batch's own buffers: the unpacked indices uploaded, the packed vertices converted.
    let plain: Option<ID3D12Device> = device.cast().ok();
    let index_at = if packing.indices.is_empty() {
        Some(0)
    } else {
        h.upload_buffer_own(packing.indices.len() as u64).map(|(upload, mapped)| {
            // SAFETY: a mapped upload buffer of that many bytes.
            unsafe { std::ptr::copy_nonoverlapping(packing.indices.as_ptr(), mapped, packing.indices.len()) };
            // SAFETY: a live buffer of ours.
            let at = unsafe { upload.GetGPUVirtualAddress() };
            m.keep(upload);
            at
        })
    };
    let mut touched = false;
    let arena = if packing.conversions.is_empty() {
        None
    } else {
        match (plain.as_ref().and_then(unpacker), plain.as_ref().and_then(|d| m.arena(d, packing.arena))) {
            (Some((root, pso)), Some(arena)) => {
                // SAFETY: an open list; the arena is ours and in unordered access, the packed
                // vertices are host copies made current on this list.
                unsafe {
                    let base = arena.GetGPUVirtualAddress();
                    list.SetComputeRootSignature(root);
                    list.SetPipelineState(pso);
                    for &(header, count, at) in &packing.conversions {
                        list.SetComputeRoot32BitConstant(0, count, 0);
                        list.SetComputeRootShaderResourceView(1, header);
                        list.SetComputeRootUnorderedAccessView(2, base + at);
                        list.Dispatch(count.div_ceil(64), 1, 1);
                    }
                    list.ResourceBarrier(&[crate::host::transition(&arena, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE)]);
                    touched = true;
                    Some((arena.clone(), base))
                }
            }
            _ => None,
        }
    };
    for (dest, flags, (mut descs, fixes, triangles)) in ready {
        {
            let kinds: Vec<String> = descs
                .iter()
                .zip(&fixes)
                .map(|(d, f)| {
                    // SAFETY: the union's triangles member, the only one these descs use.
                    let t = unsafe { d.Anonymous.Triangles };
                    format!(
                        "{}{}{} v{} i{} f{} s{}",
                        if f.vertex.is_some() { "packedV " } else { "" },
                        if f.index.is_some() { "packedI " } else { "" },
                        if t.Transform3x4 != 0 { "xform" } else { "" },
                        t.VertexCount,
                        t.IndexCount,
                        t.VertexFormat.0,
                        t.VertexBuffer.StrideInBytes
                    )
                })
                .collect();
            let mut all = BOTTOM_KINDS.lock().unwrap_or_else(|e| e.into_inner());
            if all.len() > 100_000 {
                all.clear();
            }
            all.insert(dest, kinds.join("; "));
        }
        // A bottom level whose unpacked buffers could not be made is left out.
        let mut whole = true;
        for (desc, fix) in descs.iter_mut().zip(&fixes) {
            // SAFETY: the union's triangles member, the only one these descs use.
            let t = unsafe { &mut desc.Anonymous.Triangles };
            if let Some(at) = fix.index {
                match index_at {
                    Some(base) if base != 0 => t.IndexBuffer = base + at,
                    _ => whole = false,
                }
            }
            if let Some(at) = fix.vertex {
                match &arena {
                    Some((_, base)) => t.VertexBuffer.StartAddress = base + at,
                    None => whole = false,
                }
            }
        }
        if !whole {
            COUNTS[BOTTOM_LEFT].fetch_add(1, Ordering::Relaxed);
            COUNTS[WHY_BUILD].fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let inputs = D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS {
            Type: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_BOTTOM_LEVEL,
            Flags: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAGS(flags as i32),
            NumDescs: descs.len() as u32,
            DescsLayout: D3D12_ELEMENTS_LAYOUT_ARRAY,
            Anonymous: D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS_0 { pGeometryDescs: descs.as_ptr() },
        };
        if build(&device, &list, &mut m, dest, &inputs) {
            COUNTS[BOTTOM_BUILT].fetch_add(1, Ordering::Relaxed);
            COUNTS[TRIANGLES].fetch_add(triangles, Ordering::Relaxed);
        } else {
            COUNTS[BOTTOM_LEFT].fetch_add(1, Ordering::Relaxed);
            COUNTS[WHY_BUILD].fetch_add(1, Ordering::Relaxed);
        }
    }
    if let Some((arena, _)) = &arena {
        // SAFETY: an open list; the builds that read the arena are recorded above.
        unsafe {
            list.ResourceBarrier(&[crate::host::transition(arena, D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)]);
        }
    }
    if !tops.is_empty() {
        uav_barrier(&list);
    }
    for t in tops {
        let Build::Top { dest, flags, mut instances } = t else { continue };
        // Each instance points at the host structure of the bottom level the title named;
        // one the host has none of is left out.
        let mut kept = Vec::with_capacity(instances.len());
        let mut titles = Vec::new();
        let mut places: Vec<u32> = Vec::new();
        for (place, chunk) in instances.chunks_exact_mut(INSTANCE_BYTES).enumerate() {
            let title = qword(chunk, 56);
            COUNTS[INSTANCES].fetch_add(1, Ordering::Relaxed);
            note_instance(chunk, m.structures.contains_key(&title), title);
            let Some(s) = m.structures.get(&title) else {
                COUNTS[INSTANCES_UNKNOWN].fetch_add(1, Ordering::Relaxed);
                continue;
            };
            // SAFETY: a live buffer of ours.
            let at = unsafe { s.buffer.GetGPUVirtualAddress() };
            chunk[56..64].copy_from_slice(&at.to_le_bytes());
            // The depth check: the instance's contribution to hit groups (no host program reads
            // it yet) carries a tag naming what this bottom level was built from, at this moment.
            if super::shadow::depth_check() {
                let tag = tag_bottom(title);
                chunk[52..55].copy_from_slice(&tag.to_le_bytes()[..3]);
            }
            kept.extend_from_slice(chunk);
            titles.push(title);
            places.push(place as u32);
        }
        let n = (kept.len() / INSTANCE_BYTES) as u32;
        note_top_instances(dest, &kept, &titles);
        let instance_at = if n == 0 {
            0
        } else {
            let Some((upload, mapped)) = h.upload_buffer_own(kept.len() as u64) else {
                COUNTS[TOP_LEFT].fetch_add(1, Ordering::Relaxed);
                continue;
            };
            // SAFETY: a mapped upload buffer of that many bytes.
            unsafe { std::ptr::copy_nonoverlapping(kept.as_ptr(), mapped, kept.len()) };
            // SAFETY: a live buffer of ours.
            let at = unsafe { upload.GetGPUVirtualAddress() };
            m.keep(upload);
            at
        };
        let inputs = D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS {
            Type: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_TYPE_TOP_LEVEL,
            Flags: D3D12_RAYTRACING_ACCELERATION_STRUCTURE_BUILD_FLAGS(flags as i32),
            NumDescs: n,
            DescsLayout: D3D12_ELEMENTS_LAYOUT_ARRAY,
            Anonymous: D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS_0 { InstanceDescs: instance_at },
        };
        if build(&device, &list, &mut m, dest, &inputs) {
            COUNTS[TOP_BUILT].fetch_add(1, Ordering::Relaxed);
            m.latest_top = dest;
            // The title's place of each host instance (read by host traces that record hits
            // the title's way). Written now: the buffer is new, nothing reads it yet.
            if let Some((buffer, mapped)) = h.upload_buffer_own((places.len().max(1) * 4) as u64) {
                // SAFETY: a mapped upload buffer of at least that many bytes.
                unsafe { std::ptr::copy_nonoverlapping(places.as_ptr().cast::<u8>(), mapped, places.len() * 4) };
                if let Some(old) = m.indices.insert(dest, buffer) {
                    m.retire(old);
                }
            }
            let mut recent = RECENT_TOPS.lock().unwrap_or_else(|e| e.into_inner());
            if !recent.contains(&dest) {
                recent.push_back(dest);
                if recent.len() > 8 {
                    recent.pop_front();
                }
            }
        } else {
            COUNTS[TOP_LEFT].fetch_add(1, Ordering::Relaxed);
        }
    }
    uav_barrier(&list);
    touched
}

/// One build into the host structure for `dest`.
fn build(device: &ID3D12Device5, list: &ID3D12GraphicsCommandList4, m: &mut Mirror, dest: u64, inputs: &D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS) -> bool {
    let mut info = D3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO::default();
    // SAFETY: the inputs and the descs they point at live through the call.
    unsafe { device.GetRaytracingAccelerationStructurePrebuildInfo(inputs, &mut info) };
    if info.ResultDataMaxSizeInBytes == 0 || info.ResultDataMaxSizeInBytes > 1 << 30 {
        return false;
    }
    let plain: ID3D12Device = match device.cast() {
        Ok(d) => d,
        Err(_) => return false,
    };
    let Some(at) = structure(m, &plain, dest, info.ResultDataMaxSizeInBytes) else { return false };
    let Some(scratch_at) = scratch(m, &plain, info.ScratchDataSizeInBytes.max(info.UpdateScratchDataSizeInBytes)) else { return false };
    let desc = D3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC {
        DestAccelerationStructureData: at,
        Inputs: *inputs,
        SourceAccelerationStructureData: 0,
        ScratchAccelerationStructureData: scratch_at,
    };
    // SAFETY: an open list; the destination and scratch buffers are ours and live, the
    // inputs' buffers are host copies made current on this list.
    unsafe { list.BuildRaytracingAccelerationStructure(&desc, None) };
    // The scratch memory is shared by the next build.
    uav_barrier(list);
    true
}

/// Every ten seconds, a line of what was built.
fn summary() {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = crate::host::now_ms();
    let last = LAST.load(Ordering::Relaxed);
    if now.saturating_sub(last) < 10_000 || LAST.compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed).is_err() {
        return;
    }
    flush_read_backs();
    let take = |i: usize| COUNTS[i].swap(0, Ordering::Relaxed);
    let structures = MIRROR.lock().unwrap_or_else(|e| e.into_inner()).structures.len();
    tracing::info!(
        bottom_built = take(BOTTOM_BUILT),
        bottom_left = take(BOTTOM_LEFT),
        triangles = take(TRIANGLES),
        top_built = take(TOP_BUILT),
        top_left = take(TOP_LEFT),
        instances = take(INSTANCES),
        instances_unknown = take(INSTANCES_UNKNOWN),
        not_played = take(NOT_PLAYED),
        why_read = take(WHY_READ),
        why_boxes = take(WHY_BOXES),
        why_format = take(WHY_FORMAT),
        why_align = take(WHY_ALIGN),
        why_copy = take(WHY_COPY),
        why_build = take(WHY_BUILD),
        why_range = take(WHY_RANGE),
        why_packed = take(WHY_PACKED),
        unpacked = take(UNPACKED),
        copied = take(COPIED),
        copy_unknown = take(COPY_UNKNOWN),
        rehydrated = take(REHYDRATED),
        formats_left = ?FORMATS_LEFT.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|k| (k >> 32, (k >> 16) & 0xffff, k & 0xffff)).collect::<Vec<_>>(),
        structures,
        "dxr mirror: the title's ray-tracing structures built again as the host's (last 10 s)"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up packed geometry in the console's form: two blocks of one triangle each.
    fn packed() -> Vec<u8> {
        let mut b = Vec::new();
        let mut put = |w: u32| b.extend_from_slice(&w.to_le_bytes());
        put(0x8000_0002); // two blocks
        put(2); // triangles
        put(5); // vertex slots
        // Block 0: triangle 0, slot 0. Block 1: triangle 1, slot 3.
        for (first, slot) in [(0u32, 0u32), (1, 3)] {
            put(0);
            put(first << 16 | slot);
            put(0);
            put(0);
        }
        put(1 << 7 | 2 << 14); // block 0: slots 0, 1, 2
        put(1 | 1 << 21); // block 1: slots 4, 3, 3 (corners 1, 0, 0)
        for n in [7u16, 8, 9, 2, 3, 0] {
            b.extend_from_slice(&n.to_le_bytes());
        }
        b
    }

    #[test]
    fn packed_triangles_come_out_as_the_vertices_they_name() {
        let bytes = packed();
        let at = bytes.as_ptr() as u64;
        assert_eq!(unpack_indices(at, 6, 10), Some(vec![7, 8, 9, 3, 2, 2]));
        // An index count that is not the header's, or vertices fewer than it names: not this form.
        assert_eq!(unpack_indices(at, 9, 10), None);
        assert_eq!(unpack_indices(at, 6, 9), None);
    }

    #[test]
    fn plain_indices_are_not_taken_for_packed_ones() {
        let plain: Vec<u16> = (0..12).collect();
        assert_eq!(unpack_indices(plain.as_ptr() as u64, 12, 12), None);
    }

    #[cfg(windows)]
    #[test]
    fn the_vertex_unpacker_compiles() {
        assert!(crate::hlsl::compile_compute("dxr unpack", UNPACK_VERTICES).is_ok());
    }
}
