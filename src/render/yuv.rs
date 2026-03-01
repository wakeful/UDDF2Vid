// Copyright 2026 variHQ OÜ
// SPDX-License-Identifier: BSD-3-Clause

use openh264::formats::{RgbSliceU8, YUVBuffer};

/// Convert an RGB buffer to a YUVBuffer for encoding.
pub fn rgb_to_yuv(rgb: &[u8], width: usize, height: usize) -> YUVBuffer {
    debug_assert_eq!(
        rgb.len(),
        width * height * 3,
        "RGB buffer size mismatch: expected {}x{}x3={}, got {}",
        width,
        height,
        width * height * 3,
        rgb.len()
    );
    let source = RgbSliceU8::new(rgb, (width, height));
    YUVBuffer::from_rgb8_source(source)
}
