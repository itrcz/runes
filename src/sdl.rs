//! Минимальный интерфейс SDL2. Все указатели остаются внутри этого модуля.
use super::nes::{hd, Nes};
use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr::{null, null_mut};

type Handle = *mut c_void;
const QUIT: u32 = 0x100;
const KEY_DOWN: u32 = 0x300;
const ESC: i32 = 41;
const XRGB8888: u32 = 0x16161804;

// Раскладка SDL_AudioSpec из SDL2. Пустой callback включает очередь звука.
#[repr(C)]
#[derive(Default)]
struct AudioSpec {
    freq: i32,
    format: u16,
    channels: u8,
    silence: u8,
    samples: u16,
    padding: u16,
    size: u32,
    callback: Option<unsafe extern "C" fn(Handle, *mut u8, i32)>,
    userdata: Handle,
}

// SDL_Event — объединение размером 56 байт на x64 и arm64.
// Для мыши вместо scancode идут кнопка с флагами, затем координаты x и y.
#[repr(C, align(8))]
#[derive(Default)]
struct Event {
    kind: u32,
    header: [u32; 2],
    state: u8,
    repeat: u8,
    padding: u16,
    scancode: i32,
    rest: [u32; 9],
}

// Панель под игровым полем. Используем тот же шрифт, что и в игре.
fn panel(data: &[u8], mode: u8, style: u8) -> Vec<u32> {
    let pack = hd::Pack { data, actors: true };
    let mut pixels = vec![0x102643; 768 * 40];
    for (x, text) in [
        (520, if style == 2 { "PANDA" } else { "RELIEF" }),
        (668, "HD"),
    ] {
        for (i, c) in text.bytes().enumerate() {
            for y in 0..20 {
                for j in 0..16 {
                    let ink = pack.glyph((c - b'A' + 10) as usize, j * 2, y * 32 / 20, x == 520);
                    if ink >> 24 > 100 {
                        pixels[(y + 10) * 768 + x + i * 16 + j] = ink
                    }
                }
            }
        }
    }
    for y in -12i32..=12 {
        for x in -24i32..=24 {
            let d = x - if mode != 0 { 11 } else { -11 };
            let point = &mut pixels[((20 + y) * 768 + 732 + x) as usize];
            if (x.abs() - 11).max(0).pow(2) + y * y <= 144 {
                *point = if mode != 0 { 0x20b978 } else { 0x677383 }
            }
            if d * d + y * y <= 81 {
                *point = 0xffffff
            }
        }
    }
    pixels
}

// Единственный список сигнатур для импорта из Windows DLL и системной
// библиотеки Unix. На Linux для сборки достаточно rustc и компоновщика.
macro_rules! sdl_api {
    ($(fn $name:ident($($arg:ident: $ty:ty),* $(,)?) $(-> $ret:ty)?;)*) => {
        #[cfg(windows)]
        #[link(name = "SDL2", kind = "raw-dylib")]
        extern "C" { $(fn $name($($arg:$ty),*) $(-> $ret)?;)* }

        #[cfg(unix)]
        mod dynamic {
            use super::*;
            #[cfg_attr(target_os="linux", link(name="dl"))]
            extern "C" {
                fn dlopen(file:*const c_char, mode:i32) -> Handle;
                fn dlsym(handle:Handle, symbol:*const c_char) -> Handle;
                fn dlerror() -> *const c_char;
            }

            #[allow(non_snake_case)]
            pub struct Api {
                $(pub $name: unsafe extern "C" fn($($ty),*) $(-> $ret)?,)*
            }
            pub static SDL: std::sync::OnceLock<Api> = std::sync::OnceLock::new();

            // Библиотека остаётся загруженной до выхода. Проверяем все адреса
            // до первого вызова, чтобы сразу сообщить о несовместимой версии.
            pub unsafe fn load() -> Result<Api,String> {
                #[cfg(target_os="macos")]
                let file=c"libSDL2.dylib";
                #[cfg(not(target_os="macos"))]
                let file=c"libSDL2-2.0.so.0";
                let lib=dlopen(file.as_ptr(),2);
                if lib.is_null(){
                    return Err(CStr::from_ptr(dlerror()).to_string_lossy().into_owned());
                }
                Ok(Api {
                    $($name:{
                        let address=dlsym(lib,concat!(stringify!($name),"\0").as_ptr().cast());
                        if address.is_null(){return Err(format!("SDL2: нет функции {}",stringify!($name)))}
                        std::mem::transmute::<Handle,unsafe extern "C" fn($($ty),*) $(-> $ret)?>(address)
                    },)*
                })
            }
        }
        $(
            #[cfg(unix)]
            #[allow(non_snake_case)]
            unsafe fn $name($($arg:$ty),*) $(-> $ret)? {
                (dynamic::SDL.get().expect("SDL2").$name)($($arg),*)
            }
        )*
    }
}

pub fn load() -> Result<(), String> {
    #[cfg(unix)]
    if dynamic::SDL.get().is_none() {
        let _ = dynamic::SDL.set(unsafe { dynamic::load()? });
    }
    Ok(())
}

sdl_api! {
    fn SDL_SetMainReady();
    fn SDL_Init(flags: u32) -> i32;
    fn SDL_Quit();
    fn SDL_GetError() -> *const c_char;
    fn SDL_CreateWindowAndRenderer(
        w: i32,
        h: i32,
        flags: u32,
        window: *mut Handle,
        renderer: *mut Handle,
    ) -> i32;
    fn SDL_SetWindowTitle(window: Handle, title: *const c_char);
    fn SDL_CreateTexture(renderer: Handle, format: u32, access: i32, w: i32, h: i32) -> Handle;
    fn SDL_UpdateTexture(
        texture: Handle,
        rect: *const c_void,
        pixels: *const u32,
        pitch: i32,
    ) -> i32;
    fn SDL_RenderCopy(
        renderer: Handle,
        texture: Handle,
        src: *const c_void,
        dst: *const c_void,
    ) -> i32;
    fn SDL_RenderPresent(renderer: Handle);
    fn SDL_PollEvent(event: *mut Event) -> i32;
    fn SDL_GetKeyboardState(len: *mut i32) -> *const u8;
    fn SDL_GetScancodeFromName(name: *const c_char) -> i32;
    fn SDL_OpenAudioDevice(
        name: *const c_char,
        capture: i32,
        want: *const AudioSpec,
        got: *mut AudioSpec,
        changes: i32,
    ) -> u32;
    fn SDL_GetQueuedAudioSize(device: u32) -> u32;
    fn SDL_QueueAudio(device: u32, data: *const f32, len: u32) -> i32;
    fn SDL_PauseAudioDevice(device: u32, pause: i32);
    fn SDL_Delay(ms: u32);
}

pub fn key(name: &str) -> Option<i32> {
    let name = CString::new(name).ok()?;
    let code = unsafe { SDL_GetScancodeFromName(name.as_ptr()) };
    (code > 0 && code != ESC).then_some(code)
}

pub fn play(
    nes: &mut Nes,
    codes: [i32; 8],
    title: &str,
    atlas: Option<&[u8]>,
) -> Result<(), String> {
    let title = CString::new(title).map_err(|e| e.to_string())?;
    unsafe {
        SDL_SetMainReady();
        let result = run(nes, codes, &title, atlas);
        // SDL освобождает окно, текстуру и аудиоустройство при завершении.
        SDL_Quit();
        result
    }
}

unsafe fn error() -> String {
    CStr::from_ptr(SDL_GetError())
        .to_string_lossy()
        .into_owned()
}

unsafe fn run(
    nes: &mut Nes,
    codes: [i32; 8],
    title: &CStr,
    atlas: Option<&[u8]>,
) -> Result<(), String> {
    let (mut window, mut renderer) = (null_mut(), null_mut());
    if SDL_Init(0x20 | 0x10) != 0
        || SDL_CreateWindowAndRenderer(
            768,
            if atlas.is_some() { 760 } else { 720 },
            0,
            &mut window,
            &mut renderer,
        ) != 0
    {
        return Err(error());
    }
    SDL_SetWindowTitle(window, title.as_ptr());
    let texture = SDL_CreateTexture(renderer, XRGB8888, 1, 256, 240);
    if texture.is_null() {
        return Err(error());
    }
    let hd_texture = if atlas.is_some() {
        let tex = SDL_CreateTexture(renderer, XRGB8888, 1, hd::WIDTH as i32, hd::HEIGHT as i32);
        if tex.is_null() {
            return Err(error());
        }
        tex
    } else {
        null_mut()
    };
    let mut style = 2;
    let mut mode = if atlas.is_some() { style } else { 0 };
    let bar = if atlas.is_some() {
        let t = SDL_CreateTexture(renderer, XRGB8888, 1, 768, 40);
        if t.is_null() {
            return Err(error());
        }
        t
    } else {
        null_mut()
    };
    let mut drawn = None;
    let game_rect = [0i32, 0, 768, 720];
    let bar_rect = [0i32, 720, 768, 40];
    let mut large = vec![
        0u32;
        if atlas.is_some() {
            hd::WIDTH * hd::HEIGHT
        } else {
            0
        }
    ];
    let spec = AudioSpec {
        freq: 48000,
        format: 0x8120,
        channels: 1,
        samples: 512,
        ..Default::default()
    };
    let device = SDL_OpenAudioDevice(null(), 0, &spec, null_mut(), 0);
    if device == 0 {
        return Err(error());
    }
    let mut pixels = [0u32; 256 * 240];
    let mut sound = [0f32; 800];
    let bytes = std::mem::size_of_val(&sound) as u32;
    let mut event = Event::default();
    let mut pressed = 0u8;
    let mut started = false;
    loop {
        while SDL_PollEvent(&mut event) != 0 {
            match event.kind {
                QUIT => return Ok(()),
                KEY_DOWN if event.scancode == ESC => return Ok(()),
                KEY_DOWN if atlas.is_some() && event.scancode == 58 => {
                    if event.repeat == 0 {
                        mode = if mode == 0 { style } else { 0 }
                    }
                }
                0x401 if atlas.is_some() && event.scancode & 255 == 1 && event.rest[1] >= 720 => {
                    match event.rest[0] {
                        650..=767 => mode = if mode == 0 { style } else { 0 },
                        500..=649 if mode != 0 => {
                            style = 3 - style;
                            mode = style
                        }
                        _ => (),
                    }
                }
                KEY_DOWN => {
                    if let Some(bit) = codes.iter().position(|&c| c == event.scancode) {
                        pressed |= 1 << bit
                    }
                }
                _ => (),
            }
        }
        // Два кадра запаса. Частота воспроизведения задаёт скорость игры.
        if SDL_GetQueuedAudioSize(device) >= 2 * bytes {
            SDL_Delay(1);
            continue;
        }
        let mut count = 0;
        let state = SDL_GetKeyboardState(&mut count);
        let held = std::slice::from_raw_parts(state, count as usize);
        for (bit, &code) in codes.iter().enumerate() {
            if held.get(code as usize) == Some(&1) {
                pressed |= 1 << bit
            }
        }
        let (texture, source, pitch) = if mode == 0 {
            nes.frame(pressed, &mut pixels, &mut sound);
            (texture, pixels.as_ptr(), 256 * 4)
        } else {
            let pack = hd::Pack {
                data: atlas.unwrap(),
                actors: mode == 2,
            };
            nes.render(pressed, &mut pixels, &mut sound, Some((&pack, &mut large)));
            (hd_texture, large.as_ptr(), hd::WIDTH as i32 * 4)
        };
        pressed = 0;
        if SDL_QueueAudio(device, sound.as_ptr(), bytes) != 0
            || SDL_UpdateTexture(texture, null(), source, pitch) != 0
            || SDL_RenderCopy(renderer, texture, null(), game_rect.as_ptr().cast()) != 0
        {
            return Err(error());
        }
        if let Some(data) = atlas {
            if drawn != Some(mode) {
                if SDL_UpdateTexture(bar, null(), panel(data, mode, style).as_ptr(), 768 * 4) != 0 {
                    return Err(error());
                }
                drawn = Some(mode);
            }
            if SDL_RenderCopy(renderer, bar, null(), bar_rect.as_ptr().cast()) != 0 {
                return Err(error());
            }
        }
        if !started && SDL_GetQueuedAudioSize(device) >= 2 * bytes {
            SDL_PauseAudioDevice(device, 0);
            started = true;
        }
        SDL_RenderPresent(renderer);
    }
}
