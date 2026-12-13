#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use motion_core::Project;
use motion_renderer::{render_png, RenderOptions};
use std::fs;
use std::path::PathBuf;

#[tauri::command]
fn engine_status() -> serde_json::Value {
    serde_json::json!({
        "name": "Motion Engine",
        "engineVersion": env!("CARGO_PKG_VERSION"),
        "projectSchema": "0.2",
        "renderer": "CPU 2D",
        "available": true,
        "capabilities": [
            "text and shape layers",
            "2D transforms and keyframes",
            "Bezier motion paths",
            "gradients and blend modes",
            "masks, blur, glow and drop shadows",
            "track mattes",
            "PNG frame preview"
        ],
        "limitations": [
            "3D rendering is not implemented",
            "GPU acceleration is not implemented",
            "audio and full video timeline are not implemented"
        ]
    })
}

#[tauri::command]
fn validate_project(project_json: String) -> Result<String, String> {
    let project: Project = serde_json::from_str(&project_json)
        .map_err(|error| format!("Project JSON could not be parsed: {error}"))?;
    project.validate()
        .map_err(|error| format!("Project validation failed: {error}"))?;
    Ok(project.name)
}

#[tauri::command]
fn render_preview(
    project_json: String,
    font_path: String,
    output_path: String,
    time_seconds: f64,
    overwrite: bool,
) -> Result<String, String> {
    let project: Project = serde_json::from_str(&project_json)
        .map_err(|error| format!("Project JSON could not be parsed: {error}"))?;
    project.validate()
        .map_err(|error| format!("Project validation failed: {error}"))?;

    if !time_seconds.is_finite()
        || time_seconds < 0.0
        || time_seconds >= project.composition.duration_seconds
    {
        return Err("Preview time must be within the composition duration.".into());
    }

    let font = PathBuf::from(font_path);
    if !font.is_file() {
        return Err(format!("Font file does not exist: {}", font.display()));
    }

    let output = PathBuf::from(output_path);
    if output.extension().and_then(|value| value.to_str()) != Some("png") {
        return Err("Preview output path must use the .png extension.".into());
    }
    if output.exists() && !overwrite {
        return Err(format!("Output already exists: {}", output.display()));
    }
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create preview directory: {error}"))?;
        }
    }

    render_png(
        &project,
        time_seconds,
        &font,
        &output,
        RenderOptions::default(),
    )
    .map_err(|error| format!("Preview render failed: {error}"))?;

    Ok(output.to_string_lossy().into_owned())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            engine_status,
            validate_project,
            render_preview
        ])
        .run(tauri::generate_context!())
        .expect("error while running Motion Engine Studio");
}
