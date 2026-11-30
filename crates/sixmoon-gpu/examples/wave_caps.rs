//! The wave sizes each adapter runs (and WARP's): which one can run a console wave64
//! program as it is, to check translations made for 32-lane waves against it.
//!
//!     cargo run --release -p sixmoon-gpu --example wave_caps
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::Interface;

fn report(name: &str, adapter: &windows::core::IUnknown) {
    let mut device: Option<ID3D12Device> = None;
    // SAFETY: plain creation and queries with valid sizes.
    unsafe {
        if D3D12CreateDevice(adapter, D3D_FEATURE_LEVEL_12_0, &mut device).is_err() {
            println!("{name}: no device");
            return;
        }
        let device = device.unwrap();
        let mut o1 = D3D12_FEATURE_DATA_D3D12_OPTIONS1::default();
        let _ = device.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS1, (&mut o1 as *mut D3D12_FEATURE_DATA_D3D12_OPTIONS1).cast(), std::mem::size_of_val(&o1) as u32);
        let mut sm = D3D12_FEATURE_DATA_SHADER_MODEL { HighestShaderModel: D3D_SHADER_MODEL_6_8 };
        let _ = device.CheckFeatureSupport(D3D12_FEATURE_SHADER_MODEL, (&mut sm as *mut D3D12_FEATURE_DATA_SHADER_MODEL).cast(), std::mem::size_of_val(&sm) as u32);
        println!(
            "{name}: waves {}..{} lanes, shader model {:#x}",
            o1.WaveLaneCountMin, o1.WaveLaneCountMax, sm.HighestShaderModel.0
        );
    }
}

fn main() {
    // SAFETY: plain DXGI enumeration.
    unsafe {
        let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let mut i = 0;
        while let Ok(a) = factory.EnumAdapters1(i) {
            let d = a.GetDesc1().unwrap();
            let name = String::from_utf16_lossy(&d.Description).trim_end_matches('\0').to_owned();
            report(&name, &a.cast().unwrap());
            i += 1;
        }
        let warp: IDXGIAdapter = factory.EnumWarpAdapter().unwrap();
        report("WARP", &warp.cast().unwrap());
    }
}
