#![no_std]
// Граница между Rust и AppKit. Экземпляр ядра живёт до закрытия окна.
mod nes;
use nes::Nes;

extern "C" {
    fn malloc(bytes: usize) -> *mut core::ffi::c_void;
    fn abort() -> !;
    fn write(fd: i32, ptr: *const u8, len: usize) -> isize;
}
fn error(s: &str) {
    unsafe {
        write(2, s.as_ptr(), s.len());
        write(2, b"\n".as_ptr(), 1);
    }
}
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    error("NES stopped: unsupported instruction or internal error");
    unsafe { abort() }
}
#[no_mangle]
unsafe extern "C" fn load_rom(data: *const u8, len: usize) -> *mut Nes {
    match Nes::load(core::slice::from_raw_parts(data, len)) {
        Ok(n) => {
            let ptr = malloc(core::mem::size_of::<Nes>()).cast::<Nes>();
            if !ptr.is_null() {
                ptr.write(n)
            }
            ptr
        }
        Err(e) => {
            error(e);
            core::ptr::null_mut()
        }
    }
}
#[no_mangle]
unsafe extern "C" fn run_frame(n: &mut Nes, keys: u8, pixels: *mut u32, audio: *mut f32) {
    n.frame(
        keys,
        core::slice::from_raw_parts_mut(pixels, 256 * 240),
        core::slice::from_raw_parts_mut(audio, 800),
    )
}
