//! `cherry-test`: load a cart headless, print what loaded, run it, hash or dump the picture; or run
//! a CP/M program (`--cpm`, for zexdoc/zexall).
//! Exit status: 0 pass, 1 a check failed (`--expect`), 2 error (bad image, I/O).

use clap::Parser;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(about = "Cherry's headless test harness")]
struct Args {
    /// A cart image (.sms, .gg, .sg, or a .zip holding one), or with --cpm a CP/M .COM.
    image: PathBuf,
    /// Print the boot line and exit.
    #[arg(long)]
    boot: bool,
    /// Run the image as a CP/M program on the bare Z80 and print what it prints.
    #[arg(long)]
    cpm: bool,
    /// Frames to run.
    #[arg(long, default_value_t = 60)]
    frames: u32,
    /// Write the final picture as a PNG.
    #[arg(long)]
    png: Option<PathBuf>,
    /// The PNGs show the TV picture (the border bands; cherry-ffi's and the window's frame), not
    /// the VDP's lines. Hashes stay the VDP's.
    #[arg(long)]
    screen: bool,
    /// Input script (TOML, see `cherry_test::InputScript`).
    #[arg(long)]
    input: Option<PathBuf>,
    /// Also write `<png stem>-<frame>.png` at these frames.
    #[arg(long, value_delimiter = ',')]
    shots: Vec<u32>,
    /// Expected frame hash (16 hex digits); a mismatch exits 1.
    #[arg(long)]
    expect: Option<String>,
    /// Battery RAM to power on with (a raw .sav).
    #[arg(long)]
    save_in: Option<PathBuf>,
    /// Write the battery RAM after the run (a raw 32 KB .sav), if the game used it. Never beside
    /// a cart in CHERRY_ROMS.
    #[arg(long)]
    save_out: Option<PathBuf>,
    /// Write the run's sound as a WAV (16-bit stereo, 44.1 kHz).
    #[arg(long)]
    wav: Option<PathBuf>,
    /// The TV system: ntsc or pal (default: the file name's, COMPAT "TV system").
    #[arg(long)]
    tv: Option<String>,
}

fn run(args: &Args) -> anyhow::Result<bool> {
    if args.cpm {
        let com = std::fs::read(&args.image)?;
        let r = cherry_test::cpm::run_com(&com, u64::MAX, true)?;
        println!("\n({} instructions)", r.instructions);
        return Ok(!r.output.contains("ERROR"));
    }
    let cart = cherry_test::load_cart(&args.image)?;
    println!("{}", cherry_test::boot_line(&args.image, &cart));
    if args.boot {
        return Ok(true);
    }
    let pal = match args.tv.as_deref() {
        None => cherry_test::is_pal(&args.image, &cart),
        Some("ntsc") => false,
        Some("pal") => true,
        Some(t) => anyhow::bail!("--tv {t}: ntsc or pal"),
    };
    let mut sms = cherry_core::Sms::new(&cart, pal);
    if let Some(p) = &args.save_in {
        sms.load_save_ram(&std::fs::read(p).map_err(|e| anyhow::anyhow!("{}: {e}", p.display()))?);
    }
    let script = match &args.input {
        Some(p) => cherry_test::InputScript::load(p)?,
        None => cherry_test::InputScript::default(),
    };
    let start = std::time::Instant::now();
    let mut shot_err = None;
    let mut sound: Vec<[i16; 2]> = Vec::new();
    cherry_test::run_with_input_sound(&mut sms, &script, args.frames, args.wav.is_some().then_some(&mut sound), |f, s| {
        if args.shots.contains(&f) {
            if let Some(base) = &args.png {
                let stem = base.file_stem().unwrap_or_default().to_string_lossy();
                let path = base.with_file_name(format!("{stem}-{f}.png"));
                let write = if args.screen { cherry_test::write_screen_png } else { cherry_test::write_png };
                if let Err(e) = write(s, &path) {
                    shot_err.get_or_insert(e);
                }
            }
            println!("shot {f}: {:016x}", cherry_test::frame_hash(s));
        }
    })?;
    if let Some(e) = shot_err {
        return Err(e);
    }
    let dt = start.elapsed().as_secs_f64();
    if let Some(p) = &args.png {
        if args.screen {
            cherry_test::write_screen_png(&sms, p)?
        } else {
            cherry_test::write_png(&sms, p)?
        };
    }
    if let Some(p) = &args.wav {
        cherry_test::write_wav(p, &sound, 44_100)?;
        println!("wav: {} samples ({:.1} s)", sound.len(), sound.len() as f64 / 44_100.0);
    }
    if let Some(fm) = &sms.bus.fm {
        let ch: Vec<String> = fm.ch.iter().map(|c| format!("{}{:X}/{:X}", if c.key { '+' } else { '-' }, c.inst, c.vol)).collect();
        println!(
            "fm unit: port F2h = {:02x}, rhythm 0Eh = {:02x}, channels (key inst/vol) {}",
            sms.bus.audio_ctrl,
            fm.rhythm,
            ch.join(" ")
        );
    }
    if let Some(p) = &args.save_out {
        match sms.save_ram() {
            Some(ram) => std::fs::write(p, ram).map_err(|e| anyhow::anyhow!("{}: {e}", p.display()))?,
            None => println!("no battery RAM used: {} not written", p.display()),
        }
    }
    let hash = format!("{:016x}", cherry_test::frame_hash(&sms));
    println!("frames={} hash={hash} pc={:04x} ({:.1} fps)", args.frames, sms.cpu.pc, args.frames as f64 / dt.max(1e-9));
    Ok(match &args.expect {
        Some(want) => {
            let ok = want.eq_ignore_ascii_case(&hash);
            if !ok {
                println!("FAIL: expected {want}");
            }
            ok
        }
        None => true,
    })
}

fn main() -> ExitCode {
    let args = Args::parse();
    match run(&args) {
        Ok(true) => ExitCode::from(0),
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::from(2)
        }
    }
}
