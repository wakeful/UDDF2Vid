// Copyright 2026 variHQ OÜ
// SPDX-License-Identifier: BSD-3-Clause

mod depth_graph;
pub(crate) mod frame;
mod numbers;
pub(crate) mod theme;
pub(crate) mod yuv;

use plotters::prelude::{BitMapBackend, DrawingArea};

pub(crate) type RenderArea<'a> = DrawingArea<BitMapBackend<'a>, plotters::coord::Shift>;
