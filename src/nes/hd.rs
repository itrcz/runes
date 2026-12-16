//! Экспериментальный профиль для Super Mario Bros. (Japan, USA).
//! На входе уже готовая строка PPU. Подмена не меняет память, цветовые
//! индексы, спрайт 0 и прочие сигналы, которые читает программа картриджа.
use super::video::Ppu;

pub const SCALE: usize = 4;
pub const WIDTH: usize = 256 * SCALE;
pub const HEIGHT: usize = 240 * SCALE;
const SIDE: usize = 128;
const FONT: usize = 45 * SIDE * SIDE;
const TITLE: usize = FONT + 512 * 192;
const SKY: usize = TITLE + 704 * 352;
const CAVE: usize = SKY + 2048 * 960;
pub const BYTES: usize = (CAVE + 2048 * 960) * 4;

pub struct Pack<'a> {
    pub data: &'a [u8],
    pub actors: bool,
}

// Картинки с предумноженной альфой, порядок байтов BGRA.
fn over(base: u32, tex: u32) -> u32 {
    let a = 255 - (tex >> 24);
    if a == 0 {
        return tex & 0xffffff;
    }
    if a == 255 {
        return base;
    }
    let rb = (((base & 0xff00ff) * a) >> 8) & 0xff00ff;
    let g = (((base & 0xff00) * a) >> 8) & 0xff00;
    (rb | g) + (tex & 0xffffff)
}

#[derive(Clone, Copy)]
struct Patch {
    id: usize,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

impl Ppu {
    fn at(&self, x: usize, y: usize) -> u8 {
        self.vram[self.mirror(x / 256 * 1024) + (y % 240) / 8 * 32 + (x % 256) / 8]
    }
    // Для фона восстанавливаем координаты внутри целого объекта по тайлу.
    // Они остаются привязаны к миру при прокрутке между двумя экранами.
    fn patch(&self, x: usize, y: usize) -> Option<Patch> {
        let t = self.at(x, y);
        let block = |id| {
            Some(Patch {
                id,
                x: x % 16,
                y: y % 16,
                w: 16,
                h: 16,
            })
        };
        // Ищем арку, а не отдельные кирпичи. Башня перекрывает декор.
        if (128..208).contains(&y) {
            for col in 0..10 {
                let door = (x + 512 + 32 - col * 8) % 512;
                if self.at(door, 176) == 0x9b && self.at((door + 8) % 512, 176) == 0x9c {
                    return Some(Patch {
                        id: 36,
                        x: col * 8 + x % 8,
                        y: y - 128,
                        w: 80,
                        h: 80,
                    });
                }
            }
        }
        if (176..208).contains(&y) && matches!(t, 0x86..=0x94 | 0x26) {
            for col in 0..5 {
                if self.at((x + 512 - col * 8) % 512, 176) == 0x86 {
                    return Some(Patch {
                        id: 45,
                        x: col * 8 + x % 8,
                        y: y - 176,
                        w: 40,
                        h: 32,
                    });
                }
            }
        }
        match t {
            0xb4..=0xb7 => block(0),
            0x45 | 0x47 | 0x9d | 0x9e | 0xa9 | 0xaa => block(1),
            0x53..=0x56 => block(2),
            0x60..=0x67 => {
                let i = (t - 0x60) as usize;
                Some(Patch {
                    id: 3,
                    x: i % 4 * 8 + x % 8,
                    y: i / 4 * 8 + y % 8,
                    w: 32,
                    h: 48,
                })
            }
            0x68..=0x6a | 0x26 if t != 0x26 || self.at((x + 504) % 512, y) == 0x69 => {
                let dx = match t {
                    0x68 => 0,
                    0x69 => 1,
                    0x26 => 2,
                    _ => 3,
                };
                Some(Patch {
                    id: 3,
                    x: dx * 8 + x % 8,
                    y: 16 + y % 16,
                    w: 32,
                    h: 48,
                })
            }
            0x25 | 0x35..=0x3c => {
                let bush = y >= 184;
                let top = match t {
                    0x36 | 0x37 => 0,
                    0x39..=0x3c => 16,
                    _ => 8,
                };
                let mid = (y + 8).checked_sub(top)?;
                let mut l = 0;
                let mut r = 0;
                while l < 8 && self.at((x + 512 - l * 8) % 512, mid) != 0x35 {
                    l += 1
                }
                while r < 8 && self.at((x + r * 8) % 512, mid) != 0x38 {
                    r += 1
                }
                if l == 8 || r == 8 {
                    return if bush {
                        None
                    } else {
                        Some(Patch {
                            id: 4,
                            x: x % 32,
                            y: top + y % 8,
                            w: 32,
                            h: 24,
                        })
                    };
                }
                Some(Patch {
                    id: if bush { 5 } else { 4 },
                    x: l * 8 + x % 8,
                    y: top + y % 8,
                    w: (l + r + 1) * 8,
                    h: if bush { 16 } else { 24 },
                })
            }
            0x24 | 0x26 | 0x30..=0x34 if (168..208).contains(&y) => {
                // Силуэт задаёт вершина. Боковины могут быть закрыты лестницей.
                for (top, w) in [(168, 80), (184, 48)] {
                    if y < top {
                        continue;
                    }
                    for col in 0..w / 8 {
                        let peak = (x + 512 + w / 2 - 8 - col * 8) % 512;
                        if self.at(peak, top) == 0x31 && self.at((peak + 8) % 512, top) == 0x32 {
                            return Some(Patch {
                                id: 6,
                                x: col * 8 + x % 8,
                                y: y - top,
                                w,
                                h: w / 2,
                            });
                        }
                    }
                }
                None
            }
            0xab..=0xae => block(7),
            0x57..=0x5a | 0xc4..=0xc5 => block(8),
            0xa5..=0xa8 => block(17),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
struct Actor {
    offset: usize,
    id: usize,
    x: i32,
    y: usize,
    h: usize,
    w: usize,
    slots: usize,
    behind: bool,
    vertical: bool,
    flip: bool,
}
impl Actor {
    // Альтернативный стиль: берём цвета именно из текущего кадра игры.
    // Читаем соседей через границы тайлов, чтобы не было швов на лице.
    fn ink(&self, p: &Ppu, x: i32, y: i32) -> u8 {
        if !(0..self.w as i32).contains(&x) || !(0..self.h as i32).contains(&y) {
            return 0;
        }
        let s = &p.oam[self.offset + 4 * (y as usize / 8 * (self.w / 8) + x as usize / 8)..];
        let col = if s[2] & 64 == 0 {
            x as usize & 7
        } else {
            7 - (x as usize & 7)
        };
        let row = y as usize & 7;
        let c = p.pixel(
            s[1] as usize,
            col,
            if s[2] & 128 != 0 { 7 - row } else { row },
        );
        if c == 0 {
            0
        } else {
            16 + (s[2] & 3) * 4 + c as u8
        }
    }

    fn relief(&self, p: &Ppu, line: usize, dest: &mut [u32]) {
        let y = (line - self.y) as i32;
        for x in 0..self.w as i32 {
            let center = self.ink(p, x, y);
            let left = self.ink(p, x - 1, y);
            let right = self.ink(p, x + 1, y);
            let up = self.ink(p, x, y - 1);
            let down = self.ink(p, x, y + 1);
            for dy in 0..4 {
                for dx in 0..4 {
                    let xx = ((self.x + x) * 4 + dx as i32) as usize;
                    if xx >= WIDTH {
                        continue;
                    }
                    let side = if dx < 2 { left } else { right };
                    let end = if dy < 2 { up } else { down };
                    let corner = dx.min(3 - dx) + dy.min(3 - dy);
                    let mut ink = center;
                    if left != right && up != down && side == end && corner == 0 {
                        ink = side
                    }
                    if ink == 0 {
                        continue;
                    }
                    let rgb = super::video::RGB[p.pal[ink as usize] as usize];
                    let light = 1.0
                        + if up != ink && dy == 0 { 0.28 } else { 0.0 }
                        + if left != ink && dx == 0 { 0.12 } else { 0.0 }
                        - if down != ink && dy == 3 { 0.32 } else { 0.0 }
                        - if right != ink && dx == 3 { 0.18 } else { 0.0 };
                    let channel = |v: u32| (((v & 255) as f32 * light) as u32).min(255);
                    dest[dy * WIDTH + xx] =
                        channel(rgb >> 16) << 16 | channel(rgb >> 8) << 8 | channel(rgb);
                }
            }
        }
    }

    // Места 1..8 зарезервированы игрой под героя. Временные позы роста,
    // поворота и спуска по флагу определяем по верхней видимой паре.
    fn read(s: &[u8], line: usize, offset: usize) -> Option<Self> {
        if s.len() < 8 {
            return None;
        }
        let mut x = s[3] as i32;
        let mut y = s[0] as usize + 1;
        let mut attr = s[2];
        let mut t = s[1];
        let mut right = s[5];
        if s[0] >= 239 && s[4] < 239 && matches!(right,0x6d..=0x73|0x76..=0x79|0xa0..=0xa9) {
            x = s[7] as i32 - 8;
            y = s[4] as usize + 1;
            attr = s[6];
            t = match right {
                0x6d..=0x6f => right,
                0xa1 => 0xa2,
                0xa6 => 0xa7,
                0x70 => 0x71,
                0x71 => 0x70,
                0x77 => 0x76,
                0xa0 | 0xa5 => 0xfc,
                _ => return None,
            };
        }
        // У знамени замка нижняя пара тайлов записана первой.
        if (t, right) == (0x57, 0x56) {
            y = y.checked_sub(8)?;
        }
        if line < y || line >= y + 32 || x > 255 {
            return None;
        }
        let mut flip = attr & 64 != 0;
        let mut vertical = attr & 128 != 0;
        let mut h = 16;
        let mut w = 16;
        let mut slots = 4;
        let player = matches!(offset, 4 | 12 | 20);
        let id = if player && (t < 0x60 || t == 0x9e) {
            if flip && t != right {
                core::mem::swap(&mut t, &mut right)
            }
            if s.len() < 16 {
                return None;
            }
            let lower = s[9 + 4 * flip as usize];
            let feet = s.get(17 + 4 * flip as usize).copied().unwrap_or(255);
            vertical = false;
            if offset == 4 {
                h = 32;
                slots = 8;
                match t {
                    0x00 if lower == 0x4c => 18,
                    0x00 => 19,
                    0x08 if lower == 0x28 => 22,
                    0x08 if feet == 0x30 => 18,
                    0x08 if matches!(feet, 0x2e | 0x2f) => 25,
                    0x08 => 20,
                    0x10 => 21,
                    0x18 => 23,
                    0x20 => 26,
                    _ => return None,
                }
            } else if offset == 12 {
                h = 24;
                slots = 6;
                match t {
                    0x00 => 18,
                    0x08 => 24,
                    _ => return None,
                }
            } else {
                match (t, right, lower) {
                    (0x32, 0x41, _) => 13,
                    (0x32, _, 0x90 | 0x91) | (0x3a, _, 0x92 | 0x93) => 25,
                    (0x32, _, 0x44 | 0x48) => 26,
                    (0x32, _, _) => 10,
                    (0x36, _, _) => 11,
                    (0x3a, _, 0x4f) => 9,
                    (0x3a, _, _) => 12,
                    (0x3d, _, _) => 23,
                    (0x9e, _, _) => 14,
                    _ => return None,
                }
            }
        } else {
            match (t, right) {
                (0x70, 0x71) | (0x71, 0x70) => 15,
                (0x7e, 0x7f) => {
                    slots = 3;
                    if s.get(8).copied().map(usize::from) == Some(y + 8) {
                        h = 17
                    }
                    37
                }
                (0x57, 0x56) => {
                    x -= 8;
                    42
                }
                (0x58..=0x5b, _) if offset > 32 => {
                    slots = 1;
                    w = 8;
                    h = 8;
                    44
                }
                (0xef, 0xef) => {
                    slots = 2;
                    h = 8;
                    15
                }
                (0x76, 0x77) => 16,
                (0x85, 0x85) | (0x86, 0x86) => 1,
                (0xa2, 0xa1) | (0xa1, 0xa2) | (0xa6, 0xa7) | (0xa7, 0xa6) => {
                    flip = !flip;
                    if t == 0xa2 || t == 0xa1 {
                        27
                    } else {
                        28
                    }
                }
                (0x87, 0x87) => 8,
                (0x6d..=0x6f, 0x6d..=0x6f) => 29,
                (0x8f | 0x8e, 0x8e | 0x8f) | (0x94 | 0x95, 0x94 | 0x95) => 29,
                (0xa0 | 0xa5 | 0x69 | 0x6b, _) | (0xfc, 0xa0 | 0xa5) if s.len() >= 24 => {
                    h = 24;
                    slots = 6;
                    flip = !flip;
                    if matches!(t, 0xa5 | 0x69) || right == 0xa5 {
                        28
                    } else {
                        27
                    }
                }
                (0xd6, 0xd6) => 33,
                (0x8d, 0x8d) => 32,
                (0xb2 | 0xb3 | 0xb6, 0xb2 | 0xb3 | 0xb6) => {
                    h = 24;
                    slots = 6;
                    if t == 0xb6 || right == 0xb6 {
                        31
                    } else {
                        30
                    }
                }
                (0x60..=0x63, _) if s[4] as usize + 1 == y + 8 && s[7] == s[3] => {
                    w = 8;
                    slots = 2;
                    17
                }
                (0x64..=0x67, _) => {
                    h = 8;
                    w = 8;
                    slots = 1;
                    34
                }
                _ => return None,
            }
        };
        if line >= y + h || s.len() < slots * 4 {
            return None;
        }
        // Не захватываем соседние слоты при неполной паре на краю экрана.
        for i in 0..slots {
            if id == 37 || id == 42 {
                continue;
            }
            let part = &s[i * 4..];
            if part[0] >= 239 {
                continue;
            }
            let cols = w / 8;
            if part[0] as usize + 1 != y + i / cols * 8
                || part[3] as i32 != x + ((i % cols) * 8) as i32
            {
                return None;
            }
        }
        Some(Self {
            id,
            x,
            y,
            w,
            h,
            flip,
            vertical,
            offset,
            slots,
            behind: attr & 32 != 0,
        })
    }
}

impl Pack<'_> {
    fn tex(&self, id: usize, x: usize, y: usize) -> u32 {
        let i = ((id * SIDE + y) * SIDE + x) * 4;
        u32::from_le_bytes(self.data[i..i + 4].try_into().unwrap())
    }
    pub fn line(
        &self,
        p: &Ppu,
        line: usize,
        native: &[u32],
        back: &[u32; 256],
        owner: &[u8; 256],
        dest: &mut [u32],
    ) {
        let mut actors = [None; 16];
        let mut replaced = 0u64;
        let mut count = 0;
        if p.mask & 16 != 0 && p.ctrl & 40 == 0 {
            for i in 0..64 {
                if count == actors.len() {
                    break;
                }
                if replaced & (1u64 << i) != 0 {
                    continue;
                }
                if let Some(a) = Actor::read(&p.oam[4 * i..], line, i * 4) {
                    actors[count] = Some(a);
                    count += 1;
                    replaced |= ((1u64 << a.slots) - 1) << i;
                }
            }
        }
        let title = p.at(40, 32) == 0x44 && p.at(48, 40) == 0xd0 && p.mask & 8 != 0;
        let outdoor = p.pal[0] == 0x22 && p.mask & 8 != 0 && p.ctrl & 16 != 0;
        let cave = p.pal[0] == 15 && p.pal[5] == 0x3c;
        let y = (line + p.sy) % 240;
        let mut i = 0;
        while i < 256 {
            let x = (i + p.sx + (p.ctrl as usize & 1) * 256) % 512;
            let len = (8 - x % 8).min(256 - i);
            let tile = p.at(x, y);
            let logo = title && (32..120).contains(&y) && (40..216).contains(&x);
            let patch = if p.mask & 8 != 0 && p.ctrl & 16 != 0 && line >= 32 && !logo {
                p.patch(x, y)
            } else {
                None
            };
            for dy in 0..SCALE {
                let row = &mut dest[dy * WIDTH..(dy + 1) * WIDTH];
                for j in i..i + len {
                    let sprite = owner[j] != 0 && replaced & (1u64 << (owner[j] - 1)) == 0;
                    let start = j * SCALE;
                    let span = &mut row[start..start + SCALE];
                    let lx = (x + j - i) % 8;
                    let glyph = match tile {
                        0..=35 => Some(tile as usize),
                        0x28 => Some(36),
                        0x29 => Some(37),
                        0xcf => Some(38),
                        _ => None,
                    };
                    for (dx, pixel) in span.iter_mut().enumerate() {
                        let px = j * SCALE + dx;
                        let py = line * SCALE + dy;
                        let scroll = (p.distance as i64 + px as i64).rem_euclid(4096) as usize;
                        let sx = if scroll < 2048 { scroll } else { 4095 - scroll };
                        let sky = if outdoor {
                            self.fetch(SKY + py * 2048 + sx) & 0xffffff
                        } else if cave {
                            self.fetch(CAVE + py * 2048 + sx) & 0xffffff
                        } else if p.pal[0] == 15 {
                            0x08152b + ((line / 16) as u32) * 0x010203
                        } else {
                            super::video::RGB[p.pal[0] as usize]
                        };
                        let u = lx * SCALE + dx;
                        let v = (y % 8) * SCALE + dy;
                        *pixel = if p.mask & 8 == 0 {
                            back[j]
                        } else if logo {
                            over(
                                sky,
                                self.fetch(
                                    TITLE + ((y - 32) * 4 + dy) * 704 + (x + j - i - 40) * 4 + dx,
                                ),
                            )
                        } else if let Some(k) = glyph {
                            let gold = line < 24 || title && line >= 140;
                            over(sky, self.glyph(k, u, v, gold))
                        } else if tile == 0x2e || tile == 0xce {
                            over(
                                sky,
                                self.tex(if tile == 0x2e { 17 } else { 16 }, u * 4, v * 4),
                            )
                        } else if matches!(tile, 0xa2 | 0xa3 | 0x2f | 0x3d) && !title {
                            let col = (x + j - i) % 16 * 4 + dx;
                            if tile == 0x2f || tile == 0x3d {
                                if (16..48).contains(&col) {
                                    over(sky, self.tex(38, (col - 16) * 4, v * 4))
                                } else {
                                    sky
                                }
                            } else if (27..37).contains(&col) {
                                if col < 31 {
                                    0xffe7aa
                                } else {
                                    0x875635
                                }
                            } else {
                                sky
                            }
                        } else if let Some(a) = patch {
                            let v = (a.y * SCALE + dy) * SIDE / (a.h * SCALE);
                            let u = ((a.x + j - i) * SCALE + dx) * SIDE / (a.w * SCALE);
                            let bg = if matches!(a.id, 0..=2 | 7 | 8) {
                                0x472415
                            } else {
                                sky
                            };
                            let mut ink = match a.id {
                                45 => self.tex(3, v, u),
                                0 if !outdoor => self.tex(39, u, v),
                                1 if !outdoor => self.tex(40, u, v),
                                _ => self.tex(a.id, u, v),
                            };
                            if a.id == 2 && p.pal[13] == 0x17 {
                                ink = shade(ink, 222)
                            }
                            if !outdoor && matches!(a.id, 7 | 8) {
                                let b = (ink >> 16) & 255;
                                ink = (ink & 0xff000000) | (b / 3 << 16) | (b * 3 / 4 << 8) | b;
                            }
                            over(bg, ink)
                        } else if outdoor && matches!(tile, 0x25 | 0x26 | 0x30..=0x3c) {
                            sky
                        } else if back[j] == super::video::RGB[p.pal[0] as usize] {
                            sky
                        } else {
                            emboss(back, j, dx, dy)
                        };
                        if sprite {
                            let s = &p.oam[4 * (owner[j] as usize - 1)..];
                            if !matches!(s[1], 0xf6..=0xfb | 0x50) {
                                *pixel = emboss(native, j, dx, dy)
                            }
                        }
                    }
                }
            }
            i += len;
        }
        for a in actors.iter().flatten().rev() {
            if !self.actors && a.slots == a.w * a.h / 64 && a.id != 42 {
                a.relief(p, line, dest);
                continue;
            }
            let width = match a.id {
                9 => 46,
                10 | 12 => 56,
                18 => 76,
                19..=23 => 88,
                25 => 68,
                27 | 28 => 84,
                _ => a.w * SCALE,
            };
            let start = a.x * 4 + (a.w as i32 * 4 - width as i32) / 2;
            for dy in 0..SCALE {
                let v = ((line - a.y) * SCALE + dy) * SIDE / (a.h * SCALE);
                // В NES шаг противника меняет отражение симметричной картинки.
                // Для асимметричной мордочки сохраняем направление и пружиним на шаге.
                let walk = a.id == 15 && a.h == 16;
                let v = if walk && a.flip {
                    if v < 6 {
                        continue;
                    }
                    (v - 6) * 128 / 122
                } else {
                    v
                };
                let row = &mut dest[dy * WIDTH..(dy + 1) * WIDTH];
                for dx in 0..width {
                    let pos = (start + dx as i32) as usize;
                    if pos >= WIDTH || pos < 32 && p.mask & 4 == 0 {
                        continue;
                    }
                    let j = pos / 4;
                    if a.behind && a.id != 42 && back[j] != super::video::RGB[p.pal[0] as usize] {
                        continue;
                    }
                    let u = dx * SIDE / width;
                    let ink = self.tex(
                        a.id,
                        if walk || a.flip { 127 - u } else { u },
                        if a.vertical { 127 - v } else { v },
                    );
                    row[pos] = over(row[pos], ink);
                }
            }
        }
        // Всплывающие очки в OAM кодируются парами тайлов.
        if p.mask & 16 != 0 {
            for s in p.oam.chunks_exact(4) {
                let top = s[0] as usize + 1;
                if line < top || line >= top + 8 {
                    continue;
                }
                let code = match s[1] {
                    0xf6 => 1,
                    0xf7 => 2,
                    0xf8 => 4,
                    0xf9 => 5,
                    0xfa => 8,
                    0xfb | 0x50 => 0,
                    _ => continue,
                };
                let zeros = if s[1] == 0x50 {
                    3
                } else if code == 0 {
                    2
                } else {
                    1
                };
                let left = (s[3] as usize * 4).saturating_sub(if code == 0 { 12 } else { 0 });
                for dy in 0..4 {
                    for dx in 0..(zeros * 20).min(WIDTH - left) {
                        let pixel = &mut dest[dy * WIDTH + left + dx];
                        let n = dx % 20 * 32 / 20;
                        *pixel = over(*pixel, self.glyph(code, n, (line - top) * 4 + dy, true));
                    }
                }
            }
        }
    }
    fn fetch(&self, k: usize) -> u32 {
        u32::from_le_bytes(self.data[k * 4..k * 4 + 4].try_into().unwrap())
    }
    pub(crate) fn glyph(&self, k: usize, u: usize, v: usize, gold: bool) -> u32 {
        self.fetch(FONT + ((if gold { 96 } else { 0 }) + k / 16 * 32 + v) * 512 + k % 16 * 32 + u)
    }
}
fn shade(rgb: u32, light: u32) -> u32 {
    let channel = |v: u32| (((v & 255) * light) >> 8).min(255);
    rgb & 0xff000000 | channel(rgb >> 16) << 16 | channel(rgb >> 8) << 8 | channel(rgb)
}
// Универсальный запасной материал для незнакомых деталей CHR.
fn emboss(row: &[u32], j: usize, dx: usize, dy: usize) -> u32 {
    let mut light = 266 - dy as u32 * 6;
    if dx == 0 && j > 0 && row[j - 1] != row[j] {
        light += 35
    }
    if dx == 3 && j < 255 && row[j + 1] != row[j] {
        light -= 48
    }
    shade(row[j], light)
}
