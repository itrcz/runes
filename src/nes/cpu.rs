use super::Nes;
const C: u8 = 1;
const Z: u8 = 2;
const I: u8 = 4;
const V: u8 = 64;
const N: u8 = 128;
// Базовое число тактов по коду операции. Переходы могут добавить ещё 1–2 такта.
const CLOCKS: [&[u8; 16]; 16] = [
    b"7600335032224460",
    b"2500446024204470",
    b"6600335042224460",
    b"2500446024204470",
    b"6600335032223460",
    b"2500446024204470",
    b"6600335042225460",
    b"2500446024204470",
    b"0600333020204440",
    b"2600444025200500",
    b"2620333022204440",
    b"2500444024204440",
    b"2600335022204460",
    b"2500446024204470",
    b"2600335022204460",
    b"2500446024204470",
];
impl Nes {
    fn fetch(&mut self) -> u8 {
        let v = self.read(self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }
    pub(super) fn word(&mut self, a: u16) -> u16 {
        u16::from_le_bytes([self.read(a), self.read(a.wrapping_add(1))])
    }
    fn addr(&mut self) -> u16 {
        u16::from_le_bytes([self.fetch(), self.fetch()])
    }
    // Старший байт читается в той же странице даже по адресу $xxFF.
    fn indirect(&mut self, a: u16) -> u16 {
        u16::from_le_bytes([
            self.read(a),
            self.read(a & 0xff00 | a.wrapping_add(1) & 255),
        ])
    }
    fn push(&mut self, v: u8) {
        self.ram[256 + self.s as usize] = v;
        self.s = self.s.wrapping_sub(1)
    }
    fn pop(&mut self) -> u8 {
        self.s = self.s.wrapping_add(1);
        self.ram[256 + self.s as usize]
    }
    fn save(&mut self, a: u16) {
        self.push((a >> 8) as u8);
        self.push(a as u8)
    }
    fn restore(&mut self) -> u16 {
        u16::from_le_bytes([self.pop(), self.pop()])
    }
    pub(super) fn interrupt(&mut self, vector: u16, brk: bool) {
        self.save(self.pc);
        self.push(self.p | if brk { 16 } else { 0 });
        self.p |= I;
        self.pc = self.word(vector)
    }
    fn flag(&mut self, f: u8, on: bool) {
        if on {
            self.p |= f
        } else {
            self.p &= !f
        }
    }
    // Обновляем флаги знака и нуля и возвращаем результат для записи в регистр.
    fn nz(&mut self, v: u8) -> u8 {
        self.flag(N, v >= 128);
        self.flag(Z, v == 0);
        v
    }
    fn cmp(&mut self, r: u8, v: u8) {
        self.flag(C, r >= v);
        self.nz(r.wrapping_sub(v));
    }
    fn adc(&mut self, v: u8) {
        let sum = self.a as u16 + v as u16 + (self.p & 1) as u16;
        self.flag(C, sum > 255);
        self.flag(V, (self.a ^ sum as u8) & (v ^ sum as u8) & 128 != 0);
        self.a = self.nz(sum as u8)
    }
    // Сдвиги, вращения, декремент и инкремент используют общую схему записи.
    fn modify(&mut self, op: u8, v: u8) -> u8 {
        let c = self.p & 1;
        let r = match op {
            0 | 1 => {
                self.flag(C, v >= 128);
                v << 1 | c * op
            }
            2 | 3 => {
                self.flag(C, v & 1 != 0);
                v >> 1 | (c * (op - 2)) << 7
            }
            6 => v.wrapping_sub(1),
            7 => v.wrapping_add(1),
            _ => unreachable!(),
        };
        self.nz(r)
    }
    // В трёх группах инструкций младшие пять бит задают способ адресации.
    fn operand_address(&mut self, opcode: u8) -> u16 {
        let op = opcode >> 5;
        let idx = if matches!(opcode, 0x96 | 0xb6 | 0xbe) {
            self.y
        } else {
            self.x
        };
        match opcode & 31 {
            0 | 2 | 9 => {
                let a = self.pc;
                self.fetch();
                a
            }
            1 => {
                let z = self.fetch().wrapping_add(self.x);
                self.indirect(z as u16)
            }
            4..=6 => self.fetch() as u16,
            12..=14 => self.addr(),
            20..=22 => self.fetch().wrapping_add(idx) as u16,
            17 | 25 | 28..=30 => {
                let base = if opcode & 31 == 17 {
                    let z = self.fetch();
                    self.indirect(z as u16)
                } else {
                    self.addr()
                };
                let a = base.wrapping_add(if opcode & 31 < 28 { self.y } else { idx } as u16);
                if (a ^ base) > 255 && op != 4 && (opcode & 3 == 1 || op == 5) {
                    self.cycles += 1
                }
                a
            }
            _ => panic!(
                "Unsupported opcode {opcode:02x} at {:04x}",
                self.pc.wrapping_sub(1)
            ),
        }
    }

    // Особые инструкции разбираем отдельно, остальные группируем по операции.
    pub(super) fn step(&mut self) {
        let opcode = self.fetch();
        let op = opcode >> 5;
        self.cycles += (CLOCKS[(opcode >> 4) as usize][(opcode & 15) as usize] - b'0') as i32;
        match opcode {
            0 => {
                self.pc = self.pc.wrapping_add(1);
                self.interrupt(0xfffe, true)
            }
            0x08 => self.push(self.p | 16),
            0x28 => self.p = self.pop() & !16 | 32,
            0x48 => self.push(self.a),
            0x68 => {
                let v = self.pop();
                self.a = self.nz(v)
            }
            0x20 => {
                let a = self.addr();
                self.save(self.pc.wrapping_sub(1));
                self.pc = a
            }
            0x40 => {
                self.p = self.pop() & !16 | 32;
                self.pc = self.restore()
            }
            0x60 => self.pc = self.restore().wrapping_add(1),
            0x4c => self.pc = self.addr(),
            0x6c => {
                let a = self.addr();
                self.pc = self.indirect(a)
            }
            0x18 | 0x38 | 0x58 | 0x78 | 0xb8 | 0xd8 | 0xf8 => self.flag(
                [C, C, I, I, 0, V, 8, 8][op as usize],
                opcode & 32 != 0 && opcode != 0xb8,
            ),
            0xaa => self.x = self.nz(self.a),
            0xa8 => self.y = self.nz(self.a),
            0x8a => self.a = self.nz(self.x),
            0x98 => self.a = self.nz(self.y),
            0x9a => self.s = self.x,
            0xba => self.x = self.nz(self.s),
            0xe8 => self.x = self.nz(self.x.wrapping_add(1)),
            0xca => self.x = self.nz(self.x.wrapping_sub(1)),
            0xc8 => self.y = self.nz(self.y.wrapping_add(1)),
            0x88 => self.y = self.nz(self.y.wrapping_sub(1)),
            0xea => (),
            0x0a | 0x2a | 0x4a | 0x6a => self.a = self.modify(op, self.a),
            _ if opcode & 31 == 16 => {
                let d = self.fetch() as i8;
                if (self.p & [N, V, C, Z][(op / 2) as usize] != 0) == (op & 1 != 0) {
                    let a = self.pc.wrapping_add_signed(d as i16);
                    self.cycles += 1 + ((a ^ self.pc) > 255) as i32;
                    self.pc = a
                }
            }
            _ => {
                let a = self.operand_address(opcode);
                if op == 4 {
                    self.write(a, [self.y, self.a, self.x][(opcode & 3) as usize]);
                    return;
                }
                let v = self.read(a);
                match opcode & 3 {
                    1 => match op {
                        0 => self.a = self.nz(self.a | v),
                        1 => self.a = self.nz(self.a & v),
                        2 => self.a = self.nz(self.a ^ v),
                        3 => self.adc(v),
                        5 => self.a = self.nz(v),
                        6 => self.cmp(self.a, v),
                        _ => self.adc(!v),
                    },
                    2 if op == 5 => self.x = self.nz(v),
                    2 => {
                        let r = self.modify(op, v);
                        self.write(a, r)
                    }
                    _ => match op {
                        1 => {
                            self.flag(Z, self.a & v == 0);
                            self.p = self.p & 63 | v & 192
                        }
                        5 => self.y = self.nz(v),
                        6 => self.cmp(self.y, v),
                        7 => self.cmp(self.x, v),
                        _ => panic!("Unsupported opcode {opcode:02x}"),
                    },
                }
            }
        }
    }
}
