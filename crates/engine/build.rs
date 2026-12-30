//! Compiles the shader, so that the program does not have to when it starts: that takes two seconds, and a mistake in it is
//! found here. The compiler is a part of Windows.
use std::ffi::{c_char, c_void};
use std::path::Path;

#[link(name = "d3dcompiler_47", kind = "raw-dylib")]
extern "system" {
    #[allow(clippy::too_many_arguments)]
    fn D3DCompile(
        src: *const c_void,
        len: usize,
        name: *const c_char,
        defines: *const c_void,
        include: *const c_void,
        entry: *const c_char,
        target: *const c_char,
        flags: u32,
        effect: u32,
        code: *mut *mut Blob,
        said: *mut *mut Blob,
    ) -> i32;
}
/// `ID3DBlob`, as far as it is needed. It is never given back; this program ends right after.
#[repr(C)]
struct Blob(*const Calls);
#[repr(C)]
struct Calls {
    _unknown: [usize; 3],
    at: unsafe extern "system" fn(*mut Blob) -> *const u8,
    size: unsafe extern "system" fn(*mut Blob) -> usize,
}
fn bytes(b: *mut Blob) -> &'static [u8] {
    if b.is_null() {
        return &[];
    }
    unsafe { std::slice::from_raw_parts(((*(*b).0).at)(b), ((*(*b).0).size)(b)) }
}

fn main() {
    println!("cargo:rerun-if-changed=src/dots.hlsl");
    println!("cargo:rerun-if-changed=build.rs");
    let src = std::fs::read("src/dots.hlsl").unwrap();
    let out = std::env::var("OUT_DIR").unwrap();
    for (entry, target) in [(c"whole", c"vs_5_0"), (c"light", c"ps_5_0"), (c"dots", c"ps_5_0")] {
        let (mut code, mut said) = (std::ptr::null_mut(), std::ptr::null_mut());
        // 1 << 15 is D3DCOMPILE_OPTIMIZATION_LEVEL3.
        let r = unsafe { D3DCompile(src.as_ptr() as _, src.len(), c"dots.hlsl".as_ptr(), std::ptr::null(), std::ptr::null(), entry.as_ptr(), target.as_ptr(), 1 << 15, 0, &mut code, &mut said) };
        if r < 0 {
            eprintln!("{}", String::from_utf8_lossy(bytes(said)));
            std::process::exit(1);
        }
        std::fs::write(Path::new(&out).join(format!("{}.cso", entry.to_str().unwrap())), bytes(code)).unwrap();
    }
}
