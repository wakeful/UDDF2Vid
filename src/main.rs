// Copyright 2026 variHQ OÜ
// SPDX-License-Identifier: BSD-3-Clause

mod conversions;
mod interpolation;
mod render;
mod uddf;
mod video;

use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;

use conversions::Units;
use render::theme::GraphLayout;
use uddf::parser::parse_uddf;
use video::mp4_writer::Mp4Writer;

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;

#[derive(Parser)]
#[command(
    name = "uddf2vid",
    about = "Generate dive telemetry overlay videos from UDDF files"
)]
struct Cli {
    /// Input UDDF file
    input: PathBuf,

    /// Output video file path
    #[arg(short, long, default_value = "dive.mp4")]
    output: PathBuf,

    /// Dive index for multi-dive files
    #[arg(short, long, default_value_t = 0)]
    dive: usize,

    /// Frames per second
    #[arg(short, long, default_value_t = 12)]
    fps: u32,

    /// Time compression ratio (e.g. 30 = 30x speed)
    #[arg(short, long, default_value_t = 30)]
    speed: u32,

    /// Display units
    #[arg(short, long, default_value_t = Units::Metric)]
    units: Units,

    /// H.264 bitrate in bps
    #[arg(long, default_value_t = 2_000_000)]
    bitrate: u32,
}

/// Snapshot of display-visible state for frame skipping.
#[derive(PartialEq, Eq)]
struct DisplayState {
    depth_tenths: i32,
    temp_tenths: Option<i32>,
    time_secs: u32,
    graph_pixel_x: u32,
}

fn compute_display_state(
    profile: &uddf::types::DiveProfile,
    dive_time: f64,
    layout: &GraphLayout,
    units: Units,
) -> DisplayState {
    let point = interpolation::interpolate(&profile.waypoints, dive_time);

    let depth_tenths = (units.depth(point.depth) * 10.0).round() as i32;

    let temp_tenths = point
        .temperature
        .map(|k| (units.temperature(k) * 10.0).round() as i32);

    let time_secs = point.divetime as u32;

    let pixels_per_second = layout.width as f64 / render::theme::VIEWPORT_WINDOW_SECS;
    let graph_pixel_x = (dive_time * pixels_per_second) as u32;

    DisplayState {
        depth_tenths,
        temp_tenths,
        time_secs,
        graph_pixel_x,
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    eprintln!("Parsing UDDF file: {}", cli.input.display());
    let profile = parse_uddf(&cli.input, cli.dive)?;

    eprintln!(
        "Dive #{}: max depth {:.1}m, duration {:.0}s ({} waypoints)",
        profile.metadata.dive_number.unwrap_or(0),
        profile.max_depth,
        profile.total_duration,
        profile.waypoints.len()
    );

    let dive_time_step = cli.speed as f64 / cli.fps as f64;
    let total_frames = (profile.total_duration / dive_time_step).ceil() as u32;
    let video_duration = total_frames as f64 / cli.fps as f64;

    eprintln!(
        "Output: {}x{} @ {}fps, {}x speed, {} frames ({:.1}s video)",
        WIDTH, HEIGHT, cli.fps, cli.speed, total_frames, video_duration
    );

    let layout = GraphLayout::new(WIDTH, HEIGHT);

    run_h264(&cli, &profile, total_frames, dive_time_step, &layout)?;

    eprintln!("Done! Output: {}", cli.output.display());
    Ok(())
}

fn run_h264(
    cli: &Cli,
    profile: &uddf::types::DiveProfile,
    total_frames: u32,
    dive_time_step: f64,
    layout: &GraphLayout,
) -> Result<()> {
    let file = File::create(&cli.output).context("Failed to create output file")?;
    let writer = BufWriter::new(file);

    let mut mp4 = Mp4Writer::new(writer, WIDTH, HEIGHT, cli.fps, cli.bitrate)
        .context("Failed to initialize MP4 writer")?;

    let mut frame_buffer = vec![0u8; (WIDTH * HEIGHT * 3) as usize];
    let mut prev_state: Option<DisplayState> = None;
    let mut skipped = 0u32;

    for frame in 0..total_frames {
        let dive_time = frame as f64 * dive_time_step;
        let state = compute_display_state(profile, dive_time, layout, cli.units);

        if prev_state.as_ref() == Some(&state) {
            mp4.write_prev_frame()
                .with_context(|| format!("Failed to write frame {}", frame))?;
            skipped += 1;
        } else {
            render::frame::render_frame(
                profile,
                dive_time,
                &mut frame_buffer,
                WIDTH,
                HEIGHT,
                cli.units,
            )?;
            mp4.write_rgb_frame(&frame_buffer)
                .with_context(|| format!("Failed to write frame {}", frame))?;
            prev_state = Some(state);
        }

        if frame % 100 == 0 || frame == total_frames - 1 {
            let pct = (frame + 1) as f64 / total_frames as f64 * 100.0;
            eprint!(
                "\rRendering: {:.1}% ({}/{}) [skipped: {}]",
                pct,
                frame + 1,
                total_frames,
                skipped
            );
        }
    }

    eprintln!(
        "\nFrames rendered: {}, skipped: {} ({:.0}%)",
        total_frames - skipped,
        skipped,
        skipped as f64 / total_frames as f64 * 100.0
    );

    eprintln!("Finalising MP4...");
    mp4.finalise().context("Failed to finalise MP4")?;
    Ok(())
}
