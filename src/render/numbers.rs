// Copyright 2026 variHQ OÜ
// SPDX-License-Identifier: BSD-3-Clause

use anyhow::Result;
use plotters::prelude::*;

use super::RenderArea;
use super::theme::{LABEL_COLOR, TEXT_COLOR};
use crate::conversions::{DiveTime, Units};

pub fn draw_depth_number(area: &RenderArea, depth_meters: f64, units: Units) -> Result<()> {
    let value = units.depth(depth_meters);
    let text = format!("{:.1}{}", value, units.depth_label());
    draw_centered_text(area, &text, "DEPTH")
}

pub fn draw_temperature(area: &RenderArea, temperature: Option<f64>, units: Units) -> Result<()> {
    let text = match temperature {
        Some(kelvin) => format!("{:.0}{}", units.temperature(kelvin), units.temp_label()),
        None => format!("--{}", units.temp_label()),
    };
    draw_centered_text(area, &text, "TEMP")
}

pub fn draw_dive_time(area: &RenderArea, divetime: f64) -> Result<()> {
    let text = DiveTime(divetime as u64).to_string();
    draw_centered_text(area, &text, "TIME")
}

fn draw_centered_text(area: &RenderArea, value: &str, label: &str) -> Result<()> {
    let (w, h) = area.dim_in_pixel();
    let cx = w as i32 / 2;
    let cy = h as i32 / 2 - 10;

    let value_chars = value.chars().count() as i32;
    let label_chars = label.chars().count() as i32;

    let style = TextStyle::from(("monospace", 48).into_font()).color(&TEXT_COLOR);
    area.draw_text(value, &style, (cx - value_chars * 14, cy - 15))?;

    let label_style = TextStyle::from(("monospace", 24).into_font()).color(&LABEL_COLOR);
    area.draw_text(label, &label_style, (cx - label_chars * 7, cy + 35))?;

    Ok(())
}
