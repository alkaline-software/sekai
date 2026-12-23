//! `document-icons <folder>`: the icons a file wears once it opens with Sekai,
//! drawn into a folder. Nothing is done where they are there already and what
//! they are drawn from has not changed (`drawn.txt`).

use std::path::Path;
use std::process::{exit, Command};
use std::sync::atomic::{AtomicUsize, Ordering};

fn main() {
    let Some(out) = std::env::args().nth(1) else {
        eprintln!("document-icons <folder>");
        exit(2);
    };
    if let Err(e) = write(Path::new(&out)) {
        eprintln!("document-icons: {e}");
        exit(1);
    }
}

fn write(out: &Path) -> Result<(), String> {
    let (names, stamp) = (document_icons::names(), document_icons::stamp());
    let said = out.join("drawn.txt");
    if std::fs::read_to_string(&said).is_ok_and(|s| s.trim() == stamp) && names.iter().all(|n| out.join(format!("{n}.icns")).is_file()) {
        return Ok(());
    }
    let _ = std::fs::remove_dir_all(out);
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        let all: Vec<_> = (0..workers)
            .map(|_| {
                s.spawn(|| {
                    while let Some(name) = names.get(next.fetch_add(1, Ordering::Relaxed)) {
                        one(name, out)?;
                    }
                    Ok::<(), String>(())
                })
            })
            .collect();
        all.into_iter().try_for_each(|w| w.join().map_err(|_| "a drawing failed".to_string())?)
    })?;
    std::fs::write(said, stamp).map_err(|e| e.to_string())?;
    println!("document-icons: {} drawn", names.len());
    Ok(())
}

fn one(name: &str, out: &Path) -> Result<(), String> {
    let set = out.join(format!("{name}.iconset"));
    std::fs::create_dir_all(&set).map_err(|e| e.to_string())?;
    for (file, png) in document_icons::pictures(name).ok_or_else(|| format!("{name} cannot be drawn"))? {
        std::fs::write(set.join(file), png).map_err(|e| e.to_string())?;
    }
    let made = Command::new("/usr/bin/iconutil").args(["-c", "icns", "-o"]).arg(out.join(format!("{name}.icns"))).arg(&set).status().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&set);
    if made.success() { Ok(()) } else { Err(format!("iconutil would not put {name} together")) }
}
