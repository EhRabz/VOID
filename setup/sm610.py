"""Opt-in Agility 621 and real selected GPU capability check."""
def replace(s,a,b):
    if s.count(a)!=1: raise RuntimeError("SM 6.10 patch anchor: "+a[:100])
    return s.replace(a,b,1)

def agility(s):
    s=replace(s,'pub static D3D12SDKPath: Path =','pub static mut D3D12SDKPath: Path =')
    return replace(s,'pub fn choose() {',r'''pub fn choose() {
    if std::env::var("VOID_REQUIRE_SM610").as_deref() == Ok("1") {
        let core = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("D3D12-621").join("D3D12Core.dll")));
        let version = core.and_then(|p| std::fs::read(p).ok()).and_then(|b| agility_version(&b));
        if version != Some(621) {
            eprintln!("VOID_SM610 ERROR Agility SDK 1.621 missing or invalid; reinstall through VOID.");
            std::process::exit(2);
        }
        // Set both exported loader values before the first delayed D3D12 call.
        unsafe { D3D12SDKPath = Path(c".\\D3D12-621\\".as_ptr().cast()); }
        D3D12SDKVersion.store(621, Ordering::Relaxed);
        eprintln!("D3D12 runtime: VOID experimental Agility SDK 621");
        return;
    }''')

def host(s):
    s=replace(s,'        crate::shader_replace::set_triangle_positions(corners);',r'''        if std::env::var("VOID_REQUIRE_SM610").as_deref() == Ok("1") && !corners {
            eprintln!("VOID_SM610 ERROR Selected adapter/runtime does not expose Shader Model 6.10. Update the GPU driver or use SM 6.6.");
            std::process::exit(3);
        }
        crate::shader_replace::set_triangle_positions(corners);''')
    return s+r'''
/// Same adapter selection as the game, but no game or window.
pub(crate) fn void_probe_sm610() -> Result<String, String> {
    let (device, _) = unsafe { create_host_device() }.map_err(|e| format!("D3D12 device initialization failed: {e}. Check Windows and GPU driver; use SM 6.6 if unavailable."))?;
    let desc = unsafe { CreateDXGIFactory2::<IDXGIFactory6>(DXGI_CREATE_FACTORY_FLAGS(0))
        .and_then(|f| f.EnumAdapterByLuid::<IDXGIAdapter1>(device.GetAdapterLuid()))
        .and_then(|a| a.GetDesc1()) }.ok();
    let name = desc.as_ref().map(|d| {
        let end=d.Description.iter().position(|&c| c==0).unwrap_or(d.Description.len());
        String::from_utf16_lossy(&d.Description[..end])
    }).unwrap_or_else(|| "Selected D3D12 adapter".into());
    let mut model = D3D12_FEATURE_DATA_SHADER_MODEL { HighestShaderModel: D3D_SHADER_MODEL(0x6A) };
    let result = unsafe { device.CheckFeatureSupport(D3D12_FEATURE_SHADER_MODEL, (&raw mut model).cast(), size_of_val(&model) as u32) };
    if result.is_err() || model.HighestShaderModel.0 < 0x6A {
        let hint=if desc.as_ref().is_some_and(|d|d.VendorId==0x10de) && name.to_ascii_uppercase().contains("RTX") {
            "RTX hardware is listed for this feature; install a compatible NVIDIA driver (Microsoft links the developer driver), then retry."
        } else if desc.as_ref().is_some_and(|d|d.VendorId==0x10de) && name.to_ascii_uppercase().contains("GTX") {
            "This GeForce GTX is not in the published supported hardware list for the SM 6.10 triangle-position path. Use SM 6.6."
        } else {
            "Update to a vendor driver supporting SM 6.10. If the GPU is not listed in Microsoft's feature support table, use SM 6.6."
        };
        return Err(format!("{name}: SM 6.10 is not exposed (query {:?}, returned 0x{:X}). {hint}",result,model.HighestShaderModel.0));
    }
    Ok(name)
}
'''

def shader_replace(s):
    return s+r'''
pub(crate) fn void_sm610_count() -> usize {
    FOLDER.get().and_then(|f| f.as_ref().ok())
        .map_or(0, |files| files.values().filter(|f| f.at_6_10.is_some()).count())
}
'''

def pipeline(s):
    return s+r'''
pub fn void_sm610_probe() -> Result<String, String> {
    crate::shader_replace::open()?;
    let name=crate::host::void_probe_sm610()?;
    let count=crate::shader_replace::void_sm610_count();
    if count==0 {return Err("No usable SM 6.10 replacement shaders installed. Repair VOID runtime.".into())}
    Ok(format!("{name}: SM 6.10 supported; {count} validated replacement variants"))
}
'''

def main(s):
    s=replace(s,'    Config,\n','    Config,\n    /// Check selected hardware and SM 6.10 replacement shaders without opening a game.\n    Sm610Probe,\n')
    return replace(s,'        Command::Config => show_config(),',r'''        Command::Sm610Probe => {
            let info=larp_hle::void_sm610_probe().map_err(anyhow::Error::msg)?;
            println!("VOID_SM610 OK {info}");
            Ok(())
        }
        Command::Config => show_config(),''')
