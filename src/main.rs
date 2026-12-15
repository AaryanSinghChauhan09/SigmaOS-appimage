//! SigmaOS-appimage — AppImage inspection/extraction CLI.
//!
//! Commands:
//!   info <file.AppImage>       show ELF/AppImage/squashfs details
//!   extract <file> <out.sqfs>  write the embedded squashfs to disk

use std::path::PathBuf;
use std::process::ExitCode;

use sigmaos_appimage::appimage;

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("sigmaos-appimage: {msg}");
    ExitCode::FAILURE
}

const USAGE: &str = "usage: sigmaos-appimage <command>\n\
         \n\
         commands:\n\
         \x20 info <file>              inspect an AppImage\n\
         \x20 extract <file> <out>     extract embedded squashfs";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        help();
    }
    let Some((cmd, rest)) = args.split_first() else {
        usage();
    };
    let Some(f) = rest.first() else {
        usage();
    };
    let path = PathBuf::from(f);

    match cmd.as_str() {
        "info" => match appimage::inspect(&path) {
            Ok(info) => {
                println!("file: {}", path.display());
                println!("elf: {}", info.is_elf);
                println!("appimage: {}", info.is_appimage);
                if let Some(t) = info.appimage_type {
                    println!("type: {t}");
                }
                match info.squashfs_offset {
                    Some(off) => {
                        println!("squashfs offset: {off} (0x{off:x})");
                        if let Some(size) = info.squashfs_size {
                            println!("squashfs size: {size} bytes");
                        }
                    }
                    None => println!("squashfs: not found"),
                }
                ExitCode::SUCCESS
            }
            Err(e) => fail(format!("cannot inspect {}: {e}", path.display())),
        },
        "extract" => {
            let Some(out) = rest.get(1) else { usage() };
            let out = PathBuf::from(out);
            match appimage::extract_squashfs(&path, &out) {
                Ok(n) => {
                    println!("wrote {n} bytes to {}", out.display());
                    ExitCode::SUCCESS
                }
                Err(e) => fail(format!("extract failed: {e}")),
            }
        }
        _ => usage(),
    }
}
