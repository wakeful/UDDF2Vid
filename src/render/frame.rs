// Copyright 2026 variHQ OÜ
// SPDX-License-Identifier: BSD-3-Clause

use anyhow::Result;
use plotters::prelude::*;

use super::depth_graph::draw_depth_graph;
use super::numbers::{draw_depth_number, draw_dive_time, draw_temperature};
use super::theme::{
    CHROMA_GREEN, GraphLayout, NUMBER_REGION_GAP_FRAC, NUMBER_REGION_WIDTH_FRAC,
    NUMBERS_HEIGHT_FRAC, NUMBERS_TOP_FRAC,
};
use crate::conversions::Units;
use crate::interpolation::interpolate;
use crate::uddf::types::DiveProfile;

pub fn render_frame(
    profile: &DiveProfile,
    dive_time: f64,
    buffer: &mut [u8],
    w: u32,
    h: u32,
    units: Units,
) -> Result<()> {
    let point = interpolate(&profile.waypoints, dive_time);

    let root = BitMapBackend::with_buffer(buffer, (w, h)).into_drawing_area();
    root.fill(&CHROMA_GREEN)?;

    let gl = GraphLayout::new(w, h);
    let graph_area = root
        .clone()
        .shrink((gl.x0 as i32, gl.y0 as i32), (gl.width, gl.height));
    draw_depth_graph(&graph_area, profile, dive_time)?;

    let num_y0 = (h as f64 * NUMBERS_TOP_FRAC) as u32;
    let num_h = (h as f64 * NUMBERS_HEIGHT_FRAC) as u32;
    let num_w = (w as f64 * NUMBER_REGION_WIDTH_FRAC) as u32;
    let gap = (w as f64 * NUMBER_REGION_GAP_FRAC) as u32;
    let total_num_w = num_w * 3 + gap * 2;
    let start_x = (w - total_num_w) / 2;

    let depth_area = root
        .clone()
        .shrink((start_x as i32, num_y0 as i32), (num_w, num_h));
    draw_depth_number(&depth_area, point.depth, units)?;

    let temp_area = root.clone().shrink(
        ((start_x + num_w + gap) as i32, num_y0 as i32),
        (num_w, num_h),
    );
    draw_temperature(&temp_area, point.temperature, units)?;

    let time_area = root.clone().shrink(
        ((start_x + 2 * (num_w + gap)) as i32, num_y0 as i32),
        (num_w, num_h),
    );
    draw_dive_time(&time_area, point.divetime)?;

    root.present()?;
    Ok(())
}
