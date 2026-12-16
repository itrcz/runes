//! Шина NES, загрузка картриджа и синхронизация процессора, видео и звука.
mod audio;
mod cpu;
pub mod hd;
mod video;
use audio::Apu;
use video::Ppu;

pub struct Nes {
    pc: u16,
    a: u8,
    x: u8,
    y: u8,
    s: u8,
    p: u8,
    ram: [u8; 2048],
    rom: [u8; 32768],
    ppu: Ppu,
    apu: Apu,
    keys: u8,
    shift: u8,
    strobe: bool,
    cycles: i32,
    vblank_started: bool,
}
impl Nes {
    pub fn load(data: &[u8]) -> Result<Self, &'static str> {
        if data.len() < 16 || &data[..4] != b"NES\x1a" {
            return Err("Invalid iNES header");
        }
        if !matches!(data[4], 1 | 2) || data[5] != 1 || data[6] & 0xfe != 0 || data[7] != 0 {
            return Err("Expected plain iNES NROM with CHR ROM");
        }
        let end = 16 + data[4] as usize * 16384;
        let chr = data.get(end..end + 8192).ok_or("Truncated ROM")?;
        let mut n = Self {
            pc: 0,
            a: 0,
            x: 0,
            y: 0,
            s: 0xfd,
            p: 0x24,
            ram: [0; 2048],
            rom: [0; 32768],
            ppu: Ppu::new(chr, data[6] & 1 != 0),
            apu: Apu::default(),
            keys: 0,
            shift: 0,
            strobe: false,
            cycles: 0,
            vblank_started: false,
        };
        // В NROM-128 оба окна по 16 КиБ показывают один и тот же банк.
        for bank in n.rom.chunks_mut(end - 16) {
            bank.copy_from_slice(&data[16..end]);
        }
        n.pc = n.word(0xfffc);
        Ok(n)
    }
    // Чтение $2002 в конце инструкции может попасть в начало VBlank.
    // Флаг должен быть виден до проверки прерывания NMI, иначе игра зависнет.
    fn sync_vblank(&mut self) {
        if !self.vblank_started && self.cycles * 3 >= 241 * 341 + 1 {
            self.vblank_started = true;
            self.ppu.status |= 128;
        }
    }
    fn read(&mut self, a: u16) -> u8 {
        match a {
            0..=0x1fff => self.ram[a as usize & 2047],
            0x2000..=0x3fff => {
                if a & 7 == 2 {
                    self.sync_vblank()
                }
                self.ppu.read(a & 7)
            }
            0x4015 => self.apu.status(),
            0x4016 if self.strobe => 0x40 | self.keys & 1,
            // Контроллер отдаёт по биту за чтение, начиная с кнопки A.
            0x4016 => {
                let v = self.shift;
                self.shift = v >> 1 | 128;
                0x40 | v & 1
            }
            0x4017 => 0x40,
            0x8000.. => self.rom[a as usize & (self.rom.len() - 1)],
            _ => 0,
        }
    }
    fn write(&mut self, a: u16, v: u8) {
        match a {
            0..=0x1fff => self.ram[a as usize & 2047] = v,
            0x2000..=0x3fff => self.ppu.write(a & 7, v),
            // DMA переносит одну страницу памяти в таблицу спрайтов.
            0x4014 => {
                for i in 0..256 {
                    let b = self.read((v as u16) << 8 | i);
                    self.ppu.write(4, b)
                }
                self.cycles += 513
            }
            0x4016 => {
                if self.strobe || v & 1 != 0 {
                    self.shift = self.keys
                }
                self.strobe = v & 1 != 0
            }
            0x4000..=0x400f | 0x4015 => self.apu.write(a as usize & 31, v),
            _ => (),
        }
    }
    pub fn frame(&mut self, keys: u8, pixels: &mut [u32], sound: &mut [f32]) {
        self.render(keys, pixels, sound, None)
    }
    pub fn render(
        &mut self,
        keys: u8,
        pixels: &mut [u32],
        sound: &mut [f32],
        mut hd: Option<(&hd::Pack, &mut [u32])>,
    ) {
        self.keys = keys;
        let mut sample = 0;
        self.vblank_started = false;
        // На такт CPU приходится три такта PPU, на строку — 341 такт PPU.
        for line in 0..262 {
            if line == 261 {
                self.ppu.status = 0
            }
            while self.cycles * 3 < (line + 1) * 341 {
                let nmi_was_high = self.ppu.ctrl & self.ppu.status & 128 != 0;
                self.step();
                self.sync_vblank();
                if !nmi_was_high && self.ppu.ctrl & self.ppu.status & 128 != 0 {
                    self.interrupt(0xfffa, false);
                    self.cycles += 7;
                }
            }
            if line < 240 {
                let i = line as usize * 256;
                let row = hd.as_mut().map(|(pack, out)| {
                    let start = i * hd::SCALE * hd::SCALE;
                    (*pack, &mut out[start..start + hd::WIDTH * hd::SCALE])
                });
                self.ppu.draw(line as usize, &mut pixels[i..i + 256], row)
            }
            while sample < (line as usize + 1) * 800 / 262 {
                sound[sample] = self.apu.sample();
                sample += 1;
            }
        }
        self.cycles -= 29781;
    }
}

#[cfg(test)]
mod tests;
