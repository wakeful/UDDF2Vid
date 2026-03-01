// Copyright 2026 variHQ OÜ
// SPDX-License-Identifier: BSD-3-Clause

use plotters::style::RGBColor;

pub const CHROMA_GREEN: RGBColor = RGBColor(0, 255, 0);
pub const WHITE: RGBColor = RGBColor(255, 255, 255);
pub const MARKER_COLOR: RGBColor = RGBColor(255, 80, 80);
pub const TEXT_COLOR: RGBColor = RGBColor(255, 255, 255);
pub const LABEL_COLOR: RGBColor = RGBColor(200, 200, 200);

pub const GRAPH_LINE_WIDTH: u32 = 3;
pub const MARKER_RADIUS: u32 = 6;

pub const GRAPH_TOP_MARGIN: f64 = 0.05;
pub const GRAPH_LEFT_MARGIN: f64 = 0.05;
pub const GRAPH_RIGHT_MARGIN: f64 = 0.05;
pub const GRAPH_HEIGHT_FRAC: f64 = 0.55;

pub const NUMBERS_TOP_FRAC: f64 = 0.72;
pub const NUMBERS_HEIGHT_FRAC: f64 = 0.20;
pub const NUMBER_REGION_WIDTH_FRAC: f64 = 0.25;
pub const NUMBER_REGION_GAP_FRAC: f64 = 0.05;

pub const VIEWPORT_WINDOW_SECS: f64 = 600.0;

pub struct GraphLayout {
    pub x0: u32,
    pub y0: u32,
    pub width: u32,
    pub height: u32,
}

impl GraphLayout {
    pub fn new(w: u32, h: u32) -> Self {
        let x0 = (w as f64 * GRAPH_LEFT_MARGIN) as u32;
        let y0 = (h as f64 * GRAPH_TOP_MARGIN) as u32;
        let x1 = w - (w as f64 * GRAPH_RIGHT_MARGIN) as u32;
        let y1 = (h as f64 * (GRAPH_TOP_MARGIN + GRAPH_HEIGHT_FRAC)) as u32;
        Self {
            x0,
            y0,
            width: x1 - x0,
            height: y1 - y0,
        }
    }
}
