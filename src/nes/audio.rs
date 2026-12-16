// Длительность ноты задаётся индексом в аппаратной таблице счётчика.
const LENGTH: [u8; 32] = [
    10, 254, 20, 2, 40, 4, 80, 6, 160, 8, 60, 10, 14, 12, 26, 14, 12, 16, 24, 18, 48, 20, 96, 22,
    192, 24, 72, 26, 16, 28, 32, 30,
];
#[derive(Default)]
struct Channel {
    reg: [u8; 4],
    timer: u16,
    phase: f64,
    gain: f32,
    length: u8,
    level: u8,
    divider: u8,
    sweep: u8,
    linear: u8,
    reload: bool,
}
impl Channel {
    // Огибающая меняется 240 раз в секунду, длина и частота — вдвое реже.
    fn clock(&mut self, i: usize, half: bool) {
        let r = self.reg[0];
        let tri = i == 2;
        let halt = r & if tri { 128 } else { 32 } != 0;
        if self.reload {
            self.linear = r & 127;
            self.level = 15;
            self.divider = r & 15;
            self.reload = tri && halt
        } else if tri {
            self.linear = self.linear.saturating_sub(1)
        } else if self.divider == 0 {
            self.divider = r & 15;
            if self.level > 0 {
                self.level -= 1
            } else if halt {
                self.level = 15
            }
        } else {
            self.divider -= 1
        }
        if !half {
            return;
        }
        if !halt {
            self.length = self.length.saturating_sub(1)
        }
        if i < 2 {
            let s = self.reg[1];
            if self.sweep > 0 {
                self.sweep -= 1
            } else {
                self.sweep = s >> 4 & 7;
                if s & 128 != 0 && s & 7 != 0 && self.timer >= 8 {
                    let delta = self.timer >> (s & 7);
                    self.timer = if s & 8 != 0 {
                        self.timer.saturating_sub(delta + (i == 0) as u16)
                    } else {
                        (self.timer + delta).min(2048)
                    }
                }
            }
        }
    }
}
#[derive(Default)]
pub struct Apu {
    ch: [Channel; 4],
    enabled: u8,
    tick: usize,
    noise: u16,
    low: f32,
    dc: f32,
}
impl Apu {
    pub fn status(&self) -> u8 {
        self.ch
            .iter()
            .enumerate()
            .fold(0, |v, (i, c)| v | (((c.length > 0) as u8) << i))
    }
    pub fn write(&mut self, a: usize, v: u8) {
        if a == 21 {
            self.enabled = v;
            for (i, c) in self.ch.iter_mut().enumerate() {
                if v & (1 << i) == 0 {
                    c.length = 0
                }
            }
            return;
        }
        let i = a / 4;
        let c = &mut self.ch[i];
        c.reg[a % 4] = v;
        match a % 4 {
            1 => c.sweep = 0,
            2 => c.timer = c.timer & 0x700 | v as u16,
            3 => {
                c.timer = c.timer & 255 | ((v as u16 & 7) << 8);
                if self.enabled & (1 << i) != 0 {
                    c.length = LENGTH[(v >> 3) as usize]
                }
                c.reload = true;
                if i < 2 {
                    c.phase = 0.
                }
            }
            _ => (),
        }
    }
    pub fn sample(&mut self) -> f32 {
        let mut sum = 0.;
        for (i, c) in self.ch.iter_mut().enumerate() {
            if self.tick % 200 == 0 {
                c.clock(i, self.tick % 400 == 200)
            }

            let r = c.reg[0];
            let vol = if r & 16 != 0 { r & 15 } else { c.level } as f32;
            // Центрируем сигнал до регулировки громкости.
            // Плавное изменение усиления убирает щелчки на границах нот.
            let active = c.length != 0 && (i != 2 || c.linear != 0);
            let target = if !active {
                0.
            } else if i == 2 {
                24.
            } else {
                vol
            };
            c.gain += (target - c.gain) * 0.025;
            if c.gain < 0.0001 {
                c.gain = 0.;
            }
            let rate = 1789773. / 48000.;
            if i == 3 {
                let period = [
                    4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068,
                ][(c.reg[2] & 15) as usize];
                c.phase += rate / period as f64;
                while c.phase >= 1. {
                    c.phase -= 1.;
                    if self.noise == 0 {
                        self.noise = 1
                    }
                    let tap = if c.reg[2] & 128 != 0 { 6 } else { 1 };
                    self.noise = self.noise >> 1 | ((self.noise ^ (self.noise >> tap)) & 1) << 14
                }
                sum += c.gain * if self.noise & 1 == 0 { 0.35 } else { -0.35 };
            } else {
                if c.timer > 2047 || c.timer < if i == 2 { 2 } else { 8 } {
                    continue;
                }
                let step = rate / ((c.timer + 1) as f64 * if i == 2 { 32. } else { 16. });
                let duty = [0.125, 0.25, 0.5, 0.75][(r >> 6) as usize];
                // Усредняем четыре отсчёта, чтобы смягчить фронты импульсов.
                for _ in 0..4 {
                    c.phase += step * 0.25;
                    if c.phase >= 1. {
                        c.phase -= 1.;
                    }
                    let wave = if i == 2 {
                        0.5 - (2. * c.phase as f32 - 1.).abs()
                    } else {
                        (c.phase < duty) as u8 as f32 - duty as f32
                    };
                    sum += c.gain * wave * 0.25;
                }
            }
        }
        self.tick += 1;
        self.low += 0.55 * (sum - self.low);
        self.dc += 0.005 * (self.low - self.dc);
        (self.low - self.dc) * 0.015
    }
}
