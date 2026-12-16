//! Запуск через SDL2 на Windows и Linux. На macOS основной интерфейс — AppKit.
mod nes;
mod sdl;
use std::{env, fs, io, path::PathBuf};

const DEFAULT: &str = "X Z Space Return Up Down Left Right";

fn controls(line: &str) -> Option<[i32; 8]> {
    let keys: [i32; 8] = line
        .split_whitespace()
        .map(sdl::key)
        .collect::<Option<Vec<_>>>()?
        .try_into()
        .ok()?;
    keys.iter()
        .enumerate()
        .all(|(i, k)| !keys[..i].contains(k))
        .then_some(keys)
}

fn read_line() -> io::Result<String> {
    let mut line = String::new();
    if io::stdin().read_line(&mut line)? == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(line.trim().to_owned())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    sdl::load()?;
    let exe = env::current_exe()?;
    let config = exe.with_extension("keys");
    let mut layout = fs::read_to_string(&config).unwrap_or_default();
    if controls(&layout).is_none() {
        layout = DEFAULT.into()
    }
    let path = if let Some(path) = env::args_os().nth(1) {
        PathBuf::from(path)
    } else {
        let mut games: Vec<_> = fs::read_dir(exe.parent().ok_or("Нет папки программы")?)?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("nes")))
            .collect();
        games.sort();
        if games.is_empty() {
            return Err("Положите файлы .nes рядом с программой".into());
        }
        for (i, game) in games.iter().enumerate() {
            println!("{}. {}", i + 1, game.file_name().unwrap().to_string_lossy());
        }
        println!("Введите номер игры");
        let index = read_line()?.parse::<usize>()?;
        let game = games
            .into_iter()
            .nth(index.checked_sub(1).ok_or("Неверный номер")?)
            .ok_or("Неверный номер")?;
        loop {
            println!("A B Select Start ↑ ↓ ← →\n{}\nEnter — играть или введите восемь клавиш через пробел",layout.trim());
            let new = read_line()?;
            if new.is_empty() {
                break;
            }
            if controls(&new).is_some() {
                layout = new;
                if let Err(e) = fs::write(&config, &layout) {
                    eprintln!("Не удалось сохранить настройки: {e}")
                }
                break;
            }
            println!("Нужны разные клавиши SDL2. Escape зарезервирован для выхода.");
        }
        game
    };
    let mut game = nes::Nes::load(&fs::read(&path)?)?;
    let title = format!(
        "runes  |  {}  |  Start: {}",
        path.file_name().unwrap().to_string_lossy(),
        layout.split_whitespace().nth(3).unwrap()
    );
    let atlas = fs::read(path.with_extension("hd").join("atlas.bgra"))
        .ok()
        .filter(|v| v.len() == nes::hd::BYTES);
    sdl::play(
        &mut game,
        controls(&layout).ok_or("Ошибка назначения клавиш")?,
        &title,
        atlas.as_deref(),
    )?;
    Ok(())
}
