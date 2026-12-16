//! Тестовый картридж содержит только заголовок и короткую программу 6502.
use super::Nes;

fn cartridge() -> Vec<u8> {
    let mut data = vec![0; 16 + 16384 + 8192];
    data[..6].copy_from_slice(b"NES\x1a\x01\x01");
    // JMP $8000, вектор сброса указывает на ту же инструкцию.
    data[16..19].copy_from_slice(&[0x4c, 0, 0x80]);
    data[16 + 0x3ffd] = 0x80;
    data
}

#[test]
fn rejects_invalid_rom() {
    let mut data = cartridge();
    assert!(Nes::load(&[]).is_err());
    assert!(Nes::load(&data[..data.len() - 1]).is_err());
    data[6] = 0x10;
    assert!(Nes::load(&data).is_err());
}

#[test]
fn mirrors_memory() {
    let mut nes = Nes::load(&cartridge()).unwrap();
    assert_eq!(nes.pc, 0x8000);
    assert_eq!(nes.read(0xc000), 0x4c);
    nes.write(0x800, 42);
    assert_eq!(nes.read(0x1800), 42);
}

#[test]
fn controller_is_serial() {
    let mut nes = Nes::load(&cartridge()).unwrap();
    nes.keys = 0x89;
    nes.write(0x4016, 1);
    nes.write(0x4016, 0);
    nes.keys = 0;
    for bit in [1, 0, 0, 1, 0, 0, 0, 1, 1] {
        assert_eq!(nes.read(0x4016) & 1, bit);
    }
}

#[test]
fn status_read_at_vblank() {
    let mut nes = Nes::load(&cartridge()).unwrap();
    nes.cycles = 241 * 341 / 3;
    assert_eq!(nes.read(0x2002) & 128, 0);
    nes.cycles += 1;
    assert_eq!(nes.read(0x2002) & 128, 128);
    assert_eq!(nes.read(0x2002) & 128, 0);
}

#[test]
fn frame_and_sound() {
    let mut nes = Nes::load(&cartridge()).unwrap();
    let mut pixels = [0; 256 * 240];
    let mut audio = [f32::NAN; 800];
    nes.write(0x4015, 1);
    nes.write(0x4000, 0xbf);
    nes.write(0x4002, 253);
    nes.write(0x4003, 0);
    nes.frame(0, &mut pixels, &mut audio);
    assert!(pixels.iter().all(|&p| p == 0x666666));
    assert!(audio.iter().all(|s| s.abs() <= 1.));
    assert!(audio.iter().any(|s| s.abs() > 0.01));
}
