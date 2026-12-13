use motion_core::Project;
use motion_renderer::{export_mp4_with_assets, render_png_with_media, RenderOptions};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

fn usage() {
    eprintln!(
        "Motion Engine renderer\n\n\
         Usage:\n\
           motion-render --project <project.json> --output <video.mp4> --font <font.ttf> [--ffmpeg <path>] [--overwrite]\n\
           motion-render --project <project.json> --output <frame.png> --font <font.ttf> --preview [--time <seconds>]\n"
    );
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    let mut project_path: Option<PathBuf> = None;
    let mut output_path: Option<PathBuf> = None;
    let mut font_path: Option<PathBuf> = None;
    let mut ffmpeg_path = PathBuf::from("ffmpeg");
    let mut overwrite = false;
    let mut preview = false;
    let mut time_seconds = 0.0_f64;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--project" => project_path = args.next().map(PathBuf::from),
            "--output" => output_path = args.next().map(PathBuf::from),
            "--font" => font_path = args.next().map(PathBuf::from),
            "--ffmpeg" => {
                ffmpeg_path = args.next().map(PathBuf::from)
                    .ok_or("--ffmpeg requires an executable path")?;
            }
            "--overwrite" => overwrite = true,
            "--preview" => preview = true,
            "--time" => {
                let value = args.next().ok_or("--time requires a number of seconds")?;
                time_seconds = value.parse::<f64>()?;
            }
            "--help" | "-h" => {
                usage();
                return Ok(());
            }
            unknown => return Err(format!("unknown argument: {unknown}").into()),
        }
    }

    let project_path = project_path.ok_or("--project is required")?;
    let output_path = output_path.ok_or("--output is required")?;
    let font_path = font_path.ok_or("--font is required")?;
    let asset_root = project_path.parent().filter(|path| !path.as_os_str().is_empty()).unwrap_or(std::path::Path::new("."));

    let bytes = fs::read(&project_path)?;
    let project: Project = serde_json::from_slice(&bytes)?;
    project.validate()?;

    if let Some(parent) = output_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    println!(
        "Rendering '{}' ({}x{} at {} fps, {:.2}s)...",
        project.name,
        project.composition.width,
        project.composition.height,
        project.composition.fps,
        project.composition.duration_seconds
    );

    if preview {
        if !time_seconds.is_finite()
            || time_seconds < 0.0
            || time_seconds >= project.composition.duration_seconds
        {
            return Err("--time must be within the composition duration".into());
        }
        if output_path.extension().and_then(|value| value.to_str()) != Some("png") {
            return Err("preview output path must use the .png extension".into());
        }
        if output_path.exists() && !overwrite {
            return Err(format!("output already exists: {}", output_path.display()).into());
        }
        render_png_with_media(
            &project,
            time_seconds,
            &font_path,
            &output_path,
            Some(asset_root),
            ffmpeg_path.as_deref(),
            RenderOptions::default(),
        )?;
        println!("Preview frame written to {}", output_path.display());
        return Ok(());
    }

    export_mp4_with_assets(
        &project,
        &font_path,
        &output_path,
        &ffmpeg_path,
        Some(asset_root),
        RenderOptions::default(),
        overwrite,
    )?;

    println!("Video written to {}", output_path.display());
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("motion-render: {error}");
            usage();
            ExitCode::FAILURE
        }
    }
}
