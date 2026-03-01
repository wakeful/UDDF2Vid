// Copyright 2026 variHQ OÜ
// SPDX-License-Identifier: BSD-3-Clause

use anyhow::Result;
use plotters::prelude::*;

use super::RenderArea;
use super::theme::WHITE as THEME_WHITE;
use super::theme::{GRAPH_LINE_WIDTH, MARKER_COLOR, MARKER_RADIUS, VIEWPORT_WINDOW_SECS};
use crate::uddf::types::DiveProfile;

pub fn draw_depth_graph(area: &RenderArea, profile: &DiveProfile, current_time: f64) -> Result<()> {
    let max_depth = profile.max_depth * 1.1;

    let half_window = VIEWPORT_WINDOW_SECS / 2.0;
    let view_start = if current_time <= half_window {
        0.0
    } else {
        current_time - half_window
    };
    let view_end = view_start + VIEWPORT_WINDOW_SECS;

    let mut chart = ChartBuilder::on(area)
        .margin(10)
        .x_label_area_size(0)
        .y_label_area_size(0)
        .build_cartesian_2d(view_start..view_end, max_depth..0.0_f64)?;

    chart
        .configure_mesh()
        .disable_mesh()
        .disable_axes()
        .draw()?;

    let raw_points: Vec<(f64, f64)> = profile
        .waypoints
        .iter()
        .filter(|w| w.divetime <= current_time)
        .map(|w| (w.divetime, w.depth))
        .collect();

    let smooth = catmull_rom_chain(&raw_points, 8);

    let clipped: Vec<(f64, f64)> = smooth
        .into_iter()
        .filter(|(x, _)| *x >= view_start && *x <= view_end)
        .map(|(x, y)| (x, y.clamp(0.0, max_depth)))
        .collect();

    if clipped.len() >= 2 {
        chart.draw_series(LineSeries::new(
            clipped,
            THEME_WHITE.stroke_width(GRAPH_LINE_WIDTH),
        ))?;
    }

    if let Some(&(last_time, last_depth)) = raw_points.last() {
        let marker_time = current_time.min(last_time);
        let marker_depth = last_depth.clamp(0.0, max_depth);
        chart.draw_series(std::iter::once(Circle::new(
            (marker_time, marker_depth),
            MARKER_RADIUS,
            MARKER_COLOR.filled(),
        )))?;
    }

    Ok(())
}

/// Catmull-Rom spline through all points, producing `subdivisions` intermediate
/// points between each pair. Falls back to the original points if fewer than 2.
fn catmull_rom_chain(points: &[(f64, f64)], subdivisions: usize) -> Vec<(f64, f64)> {
    if points.len() < 2 {
        return points.to_vec();
    }

    let n = points.len();
    let mut result = Vec::with_capacity((n - 1) * subdivisions + 1);

    for i in 0..n - 1 {
        let p0 = if i == 0 { points[0] } else { points[i - 1] };
        let p1 = points[i];
        let p2 = points[i + 1];
        let p3 = if i + 2 < n {
            points[i + 2]
        } else {
            points[n - 1]
        };

        for s in 0..subdivisions {
            let t = s as f64 / subdivisions as f64;
            result.push(catmull_rom(p0, p1, p2, p3, t));
        }
    }

    result.push(points[n - 1]);
    result
}

/// Evaluate a single Catmull-Rom segment at parameter t in [0, 1].
fn catmull_rom(
    p0: (f64, f64),
    p1: (f64, f64),
    p2: (f64, f64),
    p3: (f64, f64),
    t: f64,
) -> (f64, f64) {
    let t2 = t * t;
    let t3 = t2 * t;

    let x = 0.5
        * ((2.0 * p1.0)
            + (-p0.0 + p2.0) * t
            + (2.0 * p0.0 - 5.0 * p1.0 + 4.0 * p2.0 - p3.0) * t2
            + (-p0.0 + 3.0 * p1.0 - 3.0 * p2.0 + p3.0) * t3);

    let y = 0.5
        * ((2.0 * p1.1)
            + (-p0.1 + p2.1) * t
            + (2.0 * p0.1 - 5.0 * p1.1 + 4.0 * p2.1 - p3.1) * t2
            + (-p0.1 + 3.0 * p1.1 - 3.0 * p2.1 + p3.1) * t3);

    (x, y)
}
