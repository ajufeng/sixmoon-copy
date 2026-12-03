//! Who holds the card's own memory (`SIXMOON_VRAM_LEDGER=1`, diagnostics builds only).
//!
//! The memory lines name what the layer counts itself (host copies, texture blocks, targets),
//! and about 2.3 GB of the card's memory in use was in none of them (Portwatch test, 3
//! December 2026). This puts itself in the host device's `CreateCommittedResource` and
//! `CreateHeap` and, for each piece of the card's memory made (a default heap, or a committed
//! resource in one), notes the function of ours that asked for it, from the call stack, with
//! its size, and takes it off again when the piece goes (an object of ours the piece holds as
//! private data says so). Every 10 s a line gives the biggest holders alive.
//!
//! Pieces of 1 MiB and more are named one by one (a call stack each); smaller ones are counted
//! together by size only.

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicI64, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::{GUID, HRESULT, IUnknown, Interface};

/// Whether the ledger is on.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SIXMOON_VRAM_LEDGER").is_some_and(|v| v == "1"))
}

/// One holder: live bytes and pieces.
struct Holder {
    name: String,
    bytes: AtomicI64,
    pieces: AtomicI64,
    made: AtomicU64,
}

static HOLDERS: Mutex<Vec<&'static Holder>> = Mutex::new(Vec::new());
static BY_NAME: OnceLock<Mutex<HashMap<String, &'static Holder>>> = OnceLock::new();

fn holder(name: &str) -> &'static Holder {
    let map = BY_NAME.get_or_init(Default::default);
    let mut map = map.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(h) = map.get(name) {
        return h;
    }
    let h: &'static Holder = Box::leak(Box::new(Holder {
        name: name.to_owned(),
        bytes: AtomicI64::new(0),
        pieces: AtomicI64::new(0),
        made: AtomicU64::new(0),
    }));
    map.insert(name.to_owned(), h);
    HOLDERS.lock().unwrap_or_else(|e| e.into_inner()).push(h);
    h
}

type Committed = unsafe extern "system" fn(
    *mut c_void,
    *const D3D12_HEAP_PROPERTIES,
    D3D12_HEAP_FLAGS,
    *const D3D12_RESOURCE_DESC,
    D3D12_RESOURCE_STATES,
    *const D3D12_CLEAR_VALUE,
    *const GUID,
    *mut *mut c_void,
) -> HRESULT;
type Heap = unsafe extern "system" fn(*mut c_void, *const D3D12_HEAP_DESC, *const GUID, *mut *mut c_void) -> HRESULT;

static ORIGINAL_COMMITTED: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_HEAP: AtomicUsize = AtomicUsize::new(0);
/// The device, for the sizes of resources.
static DEVICE: AtomicUsize = AtomicUsize::new(0);

/// Slots of `ID3D12Device`'s table: after IUnknown's 3 and ID3D12Object's 4.
const SLOT_COMMITTED: usize = 27;
const SLOT_HEAP: usize = 28;

/// Puts the ledger in `device`'s table, if it is on.
pub(crate) fn install(device: &ID3D12Device) {
    if !on() || DEVICE.load(Ordering::Relaxed) != 0 {
        return;
    }
    use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
    DEVICE.store(device.as_raw() as usize, Ordering::Relaxed);
    // SAFETY: a COM object's first word is its table of methods; the two slots are written
    // with the page made writable for the time of it, and the originals kept first.
    unsafe {
        let table = *(device.as_raw() as *const *mut usize);
        let slots = table.add(SLOT_COMMITTED);
        debug_assert_eq!(SLOT_HEAP, SLOT_COMMITTED + 1);
        ORIGINAL_COMMITTED.store(*slots, Ordering::Relaxed);
        ORIGINAL_HEAP.store(*slots.add(1), Ordering::Relaxed);
        let mut old = 0u32;
        if VirtualProtect(slots.cast(), 16, PAGE_READWRITE, &mut old) == 0 {
            tracing::warn!("the card's memory ledger: the device's table could not be written");
            return;
        }
        *slots = committed as *const () as usize;
        *slots.add(1) = heap as *const () as usize;
        let mut back = 0u32;
        VirtualProtect(slots.cast(), 16, old, &mut back);
    }
    tracing::info!("the card's memory ledger is on: who holds the card's own memory, every 10 s (SIXMOON_VRAM_LEDGER)");
}

fn own_memory(properties: &D3D12_HEAP_PROPERTIES) -> bool {
    properties.Type == D3D12_HEAP_TYPE_DEFAULT
        || (properties.Type == D3D12_HEAP_TYPE_CUSTOM && properties.MemoryPoolPreference == D3D12_MEMORY_POOL_L1)
        || properties.Type == D3D12_HEAP_TYPE_GPU_UPLOAD
}

unsafe extern "system" fn committed(
    this: *mut c_void,
    properties: *const D3D12_HEAP_PROPERTIES,
    flags: D3D12_HEAP_FLAGS,
    desc: *const D3D12_RESOURCE_DESC,
    state: D3D12_RESOURCE_STATES,
    clear: *const D3D12_CLEAR_VALUE,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: the original, with the caller's arguments.
    let original: Committed = unsafe { std::mem::transmute(ORIGINAL_COMMITTED.load(Ordering::Relaxed)) };
    let hr = unsafe { original(this, properties, flags, desc, state, clear, iid, out) };
    // SAFETY: what the caller passed, read only on success.
    unsafe {
        if hr.is_ok()
            && !out.is_null()
            && !(*out).is_null()
            && let (Some(properties), Some(desc)) = (properties.as_ref(), desc.as_ref())
            && own_memory(properties)
        {
            let device = DEVICE.load(Ordering::Relaxed) as *mut c_void;
            let bytes = ID3D12Device::from_raw_borrowed(&device)
                .map_or(0, |d| d.GetResourceAllocationInfo(0, &[*desc]).SizeInBytes);
            note(*out, bytes, if properties.Type == D3D12_HEAP_TYPE_GPU_UPLOAD { "[bar] " } else { "" });
        }
    }
    hr
}

unsafe extern "system" fn heap(this: *mut c_void, desc: *const D3D12_HEAP_DESC, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    // SAFETY: the original, with the caller's arguments.
    let original: Heap = unsafe { std::mem::transmute(ORIGINAL_HEAP.load(Ordering::Relaxed)) };
    let hr = unsafe { original(this, desc, iid, out) };
    // SAFETY: as above.
    unsafe {
        if hr.is_ok()
            && !out.is_null()
            && !(*out).is_null()
            && let Some(desc) = desc.as_ref()
            && own_memory(&desc.Properties)
        {
            note(*out, desc.SizeInBytes, "[heap] ");
        }
    }
    hr
}

/// Smaller pieces are counted together, by size.
const NAMED_FROM: u64 = 1 << 20;

/// The function of ours that asked, from the call stack: the first frame in this crate that is
/// not the ledger nor the windows bindings, with the one that called it.
fn asker() -> String {
    let trace = std::backtrace::Backtrace::force_capture().to_string();
    let mut found: Vec<String> = Vec::new();
    for line in trace.lines() {
        let line = line.trim();
        let Some((_, name)) = line.split_once(": ") else { continue };
        if !name.contains("sixmoon") || name.contains("vramledger") || name.contains("backtrace") {
            continue;
        }
        // (No hash suffix, no closure noise.)
        let name = name.split("::h").next().unwrap_or(name).replace("::closure$0", "").replace("::{{closure}}", "");
        if found.last() != Some(&name) {
            found.push(name);
        }
        if found.len() == 2 {
            break;
        }
    }
    if found.is_empty() { "(no frame of ours)".to_owned() } else { found.join(" <- ") }
}

/// The private data a piece holds ([`Gone`]).
const KEY: GUID = GUID::from_u128(0x3c1d_9b7a_52e4_4f0d_8a61_0b7e_45c2_d913);

#[repr(C)]
struct Gone {
    methods: &'static [*const (); 3],
    references: AtomicU32,
    holder: &'static Holder,
    bytes: u64,
}

struct Methods([*const (); 3]);
// SAFETY: function addresses only.
unsafe impl Sync for Methods {}
static GONE: Methods = Methods([query as *const (), add_ref as *const (), release as *const ()]);

unsafe extern "system" fn query(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    // SAFETY: COM's arguments.
    unsafe {
        if out.is_null() {
            return HRESULT(0x8000_4003_u32 as i32);
        }
        if iid.as_ref().is_some_and(|iid| *iid == IUnknown::IID) {
            add_ref(this);
            *out = this;
            return HRESULT(0);
        }
        *out = std::ptr::null_mut();
    }
    HRESULT(0x8000_4002_u32 as i32)
}

unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    // SAFETY: one of ours, alive while a reference to it is.
    unsafe { (*this.cast::<Gone>()).references.fetch_add(1, Ordering::Relaxed) + 1 }
}

unsafe extern "system" fn release(this: *mut c_void) -> u32 {
    // SAFETY: as above; the last reference frees the box it was made as.
    unsafe {
        let left = (*this.cast::<Gone>()).references.fetch_sub(1, Ordering::AcqRel) - 1;
        if left == 0 {
            let gone = Box::from_raw(this.cast::<Gone>());
            gone.holder.bytes.fetch_sub(gone.bytes as i64, Ordering::Relaxed);
            gone.holder.pieces.fetch_sub(1, Ordering::Relaxed);
        }
        left
    }
}

/// Notes `object` (a resource or a heap, as the caller asked for it) of `bytes`.
///
/// # Safety
/// `object` is a live D3D12 object (every D3D12 interface begins with `ID3D12Object`'s methods).
unsafe fn note(object: *mut c_void, bytes: u64, kind: &str) {
    let name = if bytes >= NAMED_FROM { format!("{kind}{}", asker()) } else { format!("{kind}(pieces under 1 MiB)") };
    let holder = holder(&name);
    holder.bytes.fetch_add(bytes as i64, Ordering::Relaxed);
    holder.pieces.fetch_add(1, Ordering::Relaxed);
    holder.made.fetch_add(1, Ordering::Relaxed);
    let made = Box::into_raw(Box::new(Gone { methods: &GONE.0, references: AtomicU32::new(1), holder, bytes }));
    // SAFETY: as the caller says; our object takes one reference, given to the piece.
    unsafe {
        let gone = IUnknown::from_raw(made.cast());
        let Some(piece) = ID3D12Object::from_raw_borrowed(&object) else {
            drop(gone);
            return;
        };
        if piece.SetPrivateDataInterface(&KEY, &gone).is_err() {
            // Never taken off: counted as alive.
            std::mem::forget(gone);
        }
    }
}

/// Once a second (with the memory line): every 10 s, the biggest holders alive.
pub(crate) fn tick() {
    if !on() {
        return;
    }
    static TICKS: AtomicU64 = AtomicU64::new(0);
    if !TICKS.fetch_add(1, Ordering::Relaxed).is_multiple_of(10) {
        return;
    }
    let holders = HOLDERS.lock().unwrap_or_else(|e| e.into_inner());
    let mut alive: Vec<&&Holder> = holders.iter().filter(|h| h.bytes.load(Ordering::Relaxed) > 0).collect();
    alive.sort_by_key(|h| std::cmp::Reverse(h.bytes.load(Ordering::Relaxed)));
    let all: i64 = alive.iter().map(|h| h.bytes.load(Ordering::Relaxed)).sum();
    let mut text = format!("the card's own memory by holder (SIXMOON_VRAM_LEDGER): {} MB in all", all >> 20);
    for h in alive.iter().take(25) {
        text.push_str(&format!(
            "\n    {:>6} MB in {:>5} ({} made): {}",
            h.bytes.load(Ordering::Relaxed) >> 20,
            h.pieces.load(Ordering::Relaxed),
            h.made.load(Ordering::Relaxed),
            h.name
        ));
    }
    tracing::info!("{text}");
}
