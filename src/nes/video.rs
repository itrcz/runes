pub(super) const RGB: [u32; 64] = [
    0x666666, 0x002a88, 0x1412a7, 0x3b00a4, 0x5c007e, 0x6e0040, 0x6c0600, 0x561d00, 0x333500,
    0x0b4800, 0x005200, 0x004f08, 0x00404d, 0, 0, 0, 0xadadad, 0x155fd9, 0x4240ff, 0x7527fe,
    0xa01acc, 0xb71e7b, 0xb53120, 0x994e00, 0x6b6d00, 0x388700, 0x0c9300, 0x008f32, 0x007c8d, 0, 0,
    0, 0xfffeff, 0x64b0ff, 0x9290ff, 0xc676ff, 0xf36aff, 0xfe6ecc, 0xfe8170, 0xea9e22, 0xbcbe00,
    0x88d800, 0x5ce430, 0x45e082, 0x48cdde, 0x4f4f4f, 0, 0, 0xfffeff, 0xc0dfff, 0xd3d2ff, 0xe8c8ff,
    0xfbc2ff, 0xfec4ea, 0xfeccc5, 0xf7d8a5, 0xe4e594, 0xcfef96, 0xbdf4ab, 0xb3f3cc, 0xb5ebf2,
    0xb8b8b8, 0, 0,
];

pub struct Ppu {
    pub ctrl: u8,
    pub status: u8,
    pub(super) mask: u8,
    vertical: bool,
    chr: [u8; 8192],
    pub(super) vram: [u8; 2048],
    pub(super) pal: [u8; 32],
    pub(super) oam: [u8; 256],
    index: u8,
    addr: usize,
    second: bool,
    buffer: u8,
    pub(super) distance: i32,
    last_scroll: i32,
    pub(super) sx: usize,
    pub(super) sy: usize,
}
impl Ppu {
    pub fn new(chr: &[u8], vertical: bool) -> Self {
        Self {
            chr: chr.try_into().unwrap(),
            vertical,
            vram: [0; 2048],
            oam: [255; 256],
            ctrl: 0,
            status: 0,
            mask: 0,
            pal: [0; 32],
            index: 0,
            addr: 0,
            second: false,
            buffer: 0,
            distance: 0,
            last_scroll: 0,
            sx: 0,
            sy: 0,
        }
    }
    // Четыре логических экрана делят два физических блока по 1 КиБ.
    pub(super) fn mirror(&self, a: usize) -> usize {
        a & 1023
            | if self.vertical {
                a & 1024
            } else {
                a >> 1 & 1024
            }
    }
    fn palette(a: usize) -> usize {
        if a & 3 == 0 {
            a & 15
        } else {
            a & 31
        }
    }
    fn advance(&mut self) -> usize {
        let a = self.addr;
        self.addr = (a + if self.ctrl & 4 == 0 { 1 } else { 32 }) & 0x3fff;
        a
    }
    pub fn read(&mut self, r: u16) -> u8 {
        match r {
            2 => {
                let v = self.status;
                self.status &= 127;
                self.second = false;
                v
            }
            4 => self.oam[self.index as usize],
            7 => {
                let a = self.advance();
                let v = self.buffer;
                self.buffer = if a < 8192 {
                    self.chr[a]
                } else {
                    self.vram[self.mirror(a)]
                };
                if a >= 0x3f00 {
                    self.pal[Self::palette(a)]
                } else {
                    v
                }
            }
            _ => 0,
        }
    }
    pub fn write(&mut self, r: u16, v: u8) {
        let b = v as usize;
        match r {
            0 => self.ctrl = v,
            1 => self.mask = v,
            3 => self.index = v,
            4 => {
                self.oam[self.index as usize] = v;
                self.index = self.index.wrapping_add(1)
            }
            5 => {
                if self.second {
                    self.sy = b
                } else {
                    self.sx = b
                }
                self.second = !self.second
            }
            6 => {
                if self.second {
                    self.addr = self.addr & 0x3f00 | b
                } else {
                    // PPUADDR и PPUCTRL делят биты выбора экрана. При смене
                    // экрана игра возвращает строку счёта на первый через $2006.
                    self.ctrl = (self.ctrl & !3) | (v >> 2 & 3);
                    self.addr = (b & 63) << 8
                }
                self.second = !self.second
            }
            7 => {
                let a = self.advance();
                if a >= 0x3f00 {
                    self.pal[Self::palette(a)] = v & 63
                } else if a >= 8192 {
                    let i = self.mirror(a);
                    self.vram[i] = v
                }
            }
            _ => (),
        }
    }
    // Два битовых слоя тайла дают индекс цвета от 0 до 3.
    pub(super) fn pixel(&self, t: usize, x: usize, y: usize) -> usize {
        let i = t * 16 + (y & 7);
        let bit = 7 - (x & 7);
        ((self.chr[i] >> bit & 1) | ((self.chr[i + 8] >> bit & 1) << 1)) as usize
    }
    pub fn draw(
        &mut self,
        line: usize,
        out: &mut [u32],
        hd: Option<(&super::hd::Pack, &mut [u32])>,
    ) {
        // Запоминаем непрозрачные точки фона для приоритета спрайтов.
        // Считаем сдвиг после разделения HUD и уровня. Наматываем прокрутку
        // через границу двух экранов, даже если HD сейчас выключен.
        if line == 48 {
            let pos = self.sx as i32 + 256 * (self.ctrl as i32 & 1);
            let delta = (pos - self.last_scroll + 256).rem_euclid(512) - 256;
            if delta.abs() <= 8 && self.mask & 8 != 0 {
                self.distance = self.distance.wrapping_add(delta)
            } else {
                self.distance = 0
            }
            self.last_scroll = pos;
        }
        let mut bg = [false; 256];
        let y = (line + self.sy + (self.ctrl as usize & 2) * 120) % 480;
        for (i, p) in out.iter_mut().enumerate() {
            let mut c = 0;
            if self.mask & 8 != 0 && (i >= 8 || self.mask & 2 != 0) {
                let x = (i + self.sx + (self.ctrl as usize & 1) * 256) % 512;
                let base = self.mirror((y / 240 * 2 + x / 256) * 1024);
                let (tx, ty) = (x % 256 / 8, y % 240 / 8);
                let tile = self.vram[base + ty * 32 + tx] as usize + (self.ctrl as usize & 16) * 16;
                c = self.pixel(tile, x, y);
                if c != 0 {
                    bg[i] = true;
                    let attr = self.vram[base + 960 + ty / 4 * 8 + tx / 4] as usize;
                    c += ((attr >> ((ty & 2) * 2 + (tx & 2))) & 3) * 4;
                }
            }
            *p = RGB[self.pal[c] as usize];
        }
        let mut back = [0; 256];
        let mut owner = [0; 256];
        if hd.is_some() {
            back.copy_from_slice(out);
        }
        if self.mask & 16 != 0 {
            // Первые восемь спрайтов строки обрабатываем в порядке OAM.
            let mut taken = [false; 256];
            let mut count = 0;
            let h = if self.ctrl & 32 == 0 { 8 } else { 16 };
            for (id, s) in self.oam.chunks_exact(4).enumerate() {
                let top = s[0] as usize + 1;
                if line < top || line >= top + h {
                    continue;
                }
                count += 1;
                if count > 8 {
                    self.status |= 32;
                    break;
                }
                let attr = s[2];
                let mut row = line - top;
                if attr & 128 != 0 {
                    row = h - 1 - row
                }
                let t = s[1] as usize;
                let tile = if h == 16 {
                    (t & 1) * 256 + (t & 254) + row / 8
                } else {
                    t + (self.ctrl as usize & 8) * 32
                };
                for dx in 0..8 {
                    let i = s[3] as usize + dx;
                    if i >= 256 || taken[i] || (i < 8 && self.mask & 4 == 0) {
                        continue;
                    }
                    let c = self.pixel(tile, if attr & 64 != 0 { 7 - dx } else { dx }, row);
                    if c == 0 {
                        continue;
                    }
                    taken[i] = true;
                    if id == 0 && bg[i] && i < 255 {
                        self.status |= 64
                    }
                    if !bg[i] || attr & 32 == 0 {
                        owner[i] = id as u8 + 1;
                        out[i] = RGB[self.pal[16 + (attr as usize & 3) * 4 + c] as usize]
                    }
                }
            }
        }
        if let Some((pack, dest)) = hd {
            pack.line(self, line, out, &back, &owner, dest)
        }
    }
}
