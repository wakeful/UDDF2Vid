// Copyright 2026 variHQ OÜ
// SPDX-License-Identifier: BSD-3-Clause

use std::io::{self, Seek, SeekFrom, Write};

use openh264::encoder::{Encoder, EncoderConfig};
use openh264::formats::YUVBuffer;
use openh264::{OpenH264API, Timestamp};

use crate::render::yuv::rgb_to_yuv;

/// Pre-computed ftyp box size (constant for our configuration).
const FTYP_SIZE: u32 = 32;

/// Writes H.264 video into an MP4 container.
pub struct Mp4Writer<W: Write + Seek> {
    writer: W,
    width: u32,
    height: u32,
    fps: u32,
    encoder: Encoder,
    prev_yuv: Option<YUVBuffer>,
    sps: Vec<u8>,
    pps: Vec<u8>,
    sample_sizes: Vec<u32>,
    sync_samples: Vec<u32>,
    mdat_data_start: u64,
    frame_count: u32,
}

impl<W: Write + Seek> Mp4Writer<W> {
    pub fn new(mut writer: W, width: u32, height: u32, fps: u32, bitrate: u32) -> io::Result<Self> {
        let api = OpenH264API::from_source();

        let config = EncoderConfig::new()
            .bitrate(openh264::encoder::BitRate::from_bps(bitrate))
            .max_frame_rate(openh264::encoder::FrameRate::from_hz(fps as f32));

        let encoder =
            Encoder::with_api_config(api, config).map_err(|e| io::Error::other(e.to_string()))?;

        let ftyp = build_ftyp();
        writer.write_all(&ftyp)?;

        writer.write_all(&[0u8; 4])?;
        writer.write_all(b"mdat")?;
        let mdat_data_start = writer.stream_position()?;

        Ok(Mp4Writer {
            writer,
            width,
            height,
            fps,
            encoder,
            prev_yuv: None,
            sps: Vec::new(),
            pps: Vec::new(),
            sample_sizes: Vec::new(),
            sync_samples: Vec::new(),
            mdat_data_start,
            frame_count: 0,
        })
    }

    pub fn write_rgb_frame(&mut self, rgb: &[u8]) -> io::Result<()> {
        let yuv = rgb_to_yuv(rgb, self.width as usize, self.height as usize);
        self.encode_yuv(&yuv)?;
        self.prev_yuv = Some(yuv);
        Ok(())
    }

    pub fn write_prev_frame(&mut self) -> io::Result<()> {
        if let Some(yuv) = self.prev_yuv.take() {
            let result = self.encode_yuv(&yuv);
            self.prev_yuv = Some(yuv);
            result
        } else {
            let yuv = YUVBuffer::new(self.width as usize, self.height as usize);
            self.encode_yuv(&yuv)
        }
    }

    fn encode_yuv(&mut self, yuv: &YUVBuffer) -> io::Result<()> {
        let ts = Timestamp::from_millis(self.frame_count as u64 * 1000 / self.fps as u64);
        let bitstream = self
            .encoder
            .encode_at(yuv, ts)
            .map_err(|e| io::Error::other(e.to_string()))?;

        self.frame_count += 1;
        let mut sample_size = 0u32;
        let mut is_keyframe = false;

        for layer_idx in 0..bitstream.num_layers() {
            let Some(layer) = bitstream.layer(layer_idx) else {
                continue;
            };

            for nal_idx in 0..layer.nal_count() {
                let Some(nal_data) = layer.nal_unit(nal_idx) else {
                    continue;
                };

                if nal_data.is_empty() {
                    continue;
                }

                let raw_nal = strip_start_code(nal_data);
                if raw_nal.is_empty() {
                    continue;
                }

                let nal_type = raw_nal[0] & 0x1F;

                if nal_type == 7 && self.sps.is_empty() {
                    self.sps = raw_nal.to_vec();
                    continue;
                }
                if nal_type == 8 && self.pps.is_empty() {
                    self.pps = raw_nal.to_vec();
                    continue;
                }

                if nal_type == 5 {
                    is_keyframe = true;
                }

                let len = raw_nal.len() as u32;
                self.writer.write_all(&len.to_be_bytes())?;
                self.writer.write_all(raw_nal)?;
                sample_size += 4 + len;
            }
        }

        if sample_size > 0 {
            self.sample_sizes.push(sample_size);
            if is_keyframe {
                self.sync_samples.push(self.sample_sizes.len() as u32);
            }
        }

        Ok(())
    }

    pub fn finalise(mut self) -> io::Result<()> {
        let mdat_end = self.writer.stream_position()?;
        let mdat_size = (mdat_end - self.mdat_data_start + 8) as u32;

        self.writer
            .seek(SeekFrom::Start(self.mdat_data_start - 8))?;
        self.writer.write_all(&mdat_size.to_be_bytes())?;

        self.writer.seek(SeekFrom::End(0))?;

        let moov = self.build_moov();
        self.writer.write_all(&moov)?;

        self.writer.flush()?;
        Ok(())
    }

    fn duration_ms(&self) -> u32 {
        if self.fps > 0 {
            (self.sample_sizes.len() as f64 / self.fps as f64 * 1000.0) as u32
        } else {
            0
        }
    }

    fn build_moov(&self) -> Vec<u8> {
        let num_samples = self.sample_sizes.len() as u32;
        let mdat_data_offset = FTYP_SIZE + 8;

        let mvhd = build_mvhd(self.duration_ms());
        let trak = self.build_trak(num_samples, mdat_data_offset);

        make_box(b"moov", &[&mvhd, &trak])
    }

    fn build_trak(&self, duration_ticks: u32, mdat_data_offset: u32) -> Vec<u8> {
        let tkhd = build_tkhd(self.width, self.height, self.duration_ms());
        let mdia = self.build_mdia(duration_ticks, mdat_data_offset);

        make_box(b"trak", &[&tkhd, &mdia])
    }

    fn build_mdia(&self, duration_ticks: u32, mdat_data_offset: u32) -> Vec<u8> {
        let mdhd = build_mdhd(self.fps, duration_ticks);
        let hdlr = build_hdlr();
        let minf = self.build_minf(mdat_data_offset);

        make_box(b"mdia", &[&mdhd, &hdlr, &minf])
    }

    fn build_minf(&self, mdat_data_offset: u32) -> Vec<u8> {
        let vmhd = build_vmhd();
        let dinf = build_dinf();
        let stbl = self.build_stbl(mdat_data_offset);

        make_box(b"minf", &[&vmhd, &dinf, &stbl])
    }

    fn build_stbl(&self, mdat_data_offset: u32) -> Vec<u8> {
        let stsd = self.build_stsd();
        let stts = build_stts(self.sample_sizes.len() as u32);
        let stsc = build_stsc();
        let stsz = build_stsz(&self.sample_sizes);
        let stco = build_stco_with_sizes(mdat_data_offset, &self.sample_sizes);
        let stss = build_stss(&self.sync_samples);

        make_box(b"stbl", &[&stsd, &stts, &stsc, &stsz, &stco, &stss])
    }

    fn build_stsd(&self) -> Vec<u8> {
        let avcc = build_avcc(&self.sps, &self.pps);
        let avc1 = build_avc1(self.width as u16, self.height as u16, &avcc);

        let mut content = Vec::new();
        content.extend_from_slice(&1u32.to_be_bytes());
        content.extend_from_slice(&avc1);

        make_full_box(b"stsd", 0, 0, &content)
    }
}

fn make_box(box_type: &[u8; 4], children: &[&[u8]]) -> Vec<u8> {
    let content_size: usize = children.iter().map(|c| c.len()).sum();
    let total = 8 + content_size;
    let mut buf = Vec::with_capacity(total);
    buf.extend_from_slice(&(total as u32).to_be_bytes());
    buf.extend_from_slice(box_type);
    for child in children {
        buf.extend_from_slice(child);
    }
    buf
}

fn make_box_raw(box_type: &[u8; 4], content: &[u8]) -> Vec<u8> {
    let total = 8 + content.len();
    let mut buf = Vec::with_capacity(total);
    buf.extend_from_slice(&(total as u32).to_be_bytes());
    buf.extend_from_slice(box_type);
    buf.extend_from_slice(content);
    buf
}

fn make_full_box(box_type: &[u8; 4], version: u8, flags: u32, content: &[u8]) -> Vec<u8> {
    let total = 12 + content.len();
    let mut buf = Vec::with_capacity(total);
    buf.extend_from_slice(&(total as u32).to_be_bytes());
    buf.extend_from_slice(box_type);
    buf.push(version);
    let f = flags.to_be_bytes();
    buf.extend_from_slice(&f[1..4]);
    buf.extend_from_slice(content);
    buf
}

fn build_ftyp() -> Vec<u8> {
    let mut content = Vec::new();
    content.extend_from_slice(b"isom");
    content.extend_from_slice(&0u32.to_be_bytes());
    content.extend_from_slice(b"isom");
    content.extend_from_slice(b"iso2");
    content.extend_from_slice(b"avc1");
    content.extend_from_slice(b"mp41");
    make_box_raw(b"ftyp", &content)
}

fn build_mvhd(duration_ms: u32) -> Vec<u8> {
    let mut c = Vec::new();
    c.extend_from_slice(&0u32.to_be_bytes());
    c.extend_from_slice(&0u32.to_be_bytes());
    c.extend_from_slice(&1000u32.to_be_bytes());
    c.extend_from_slice(&duration_ms.to_be_bytes());
    c.extend_from_slice(&0x00010000u32.to_be_bytes());
    c.extend_from_slice(&0x0100u16.to_be_bytes());
    c.extend_from_slice(&[0u8; 10]);

    c.extend_from_slice(&0x00010000u32.to_be_bytes());
    c.extend_from_slice(&[0u8; 12]);
    c.extend_from_slice(&0x00010000u32.to_be_bytes());
    c.extend_from_slice(&[0u8; 12]);
    c.extend_from_slice(&0x40000000u32.to_be_bytes());
    c.extend_from_slice(&[0u8; 24]);
    c.extend_from_slice(&2u32.to_be_bytes());
    make_full_box(b"mvhd", 0, 0, &c)
}

fn build_tkhd(width: u32, height: u32, duration_ms: u32) -> Vec<u8> {
    let mut c = Vec::new();
    c.extend_from_slice(&0u32.to_be_bytes());
    c.extend_from_slice(&0u32.to_be_bytes());
    c.extend_from_slice(&1u32.to_be_bytes());
    c.extend_from_slice(&0u32.to_be_bytes());
    c.extend_from_slice(&duration_ms.to_be_bytes());
    c.extend_from_slice(&[0u8; 8]);
    c.extend_from_slice(&0u16.to_be_bytes());
    c.extend_from_slice(&0u16.to_be_bytes());
    c.extend_from_slice(&0u16.to_be_bytes());
    c.extend_from_slice(&0u16.to_be_bytes());

    c.extend_from_slice(&0x00010000u32.to_be_bytes());
    c.extend_from_slice(&[0u8; 12]);
    c.extend_from_slice(&0x00010000u32.to_be_bytes());
    c.extend_from_slice(&[0u8; 12]);
    c.extend_from_slice(&0x40000000u32.to_be_bytes());

    c.extend_from_slice(&(width << 16).to_be_bytes());
    c.extend_from_slice(&(height << 16).to_be_bytes());
    make_full_box(b"tkhd", 0, 3, &c)
}

fn build_mdhd(timescale: u32, duration_ticks: u32) -> Vec<u8> {
    let mut c = Vec::new();
    c.extend_from_slice(&0u32.to_be_bytes());
    c.extend_from_slice(&0u32.to_be_bytes());
    c.extend_from_slice(&timescale.to_be_bytes());
    c.extend_from_slice(&duration_ticks.to_be_bytes());
    c.extend_from_slice(&0x55C40000u32.to_be_bytes());
    make_full_box(b"mdhd", 0, 0, &c)
}

fn build_hdlr() -> Vec<u8> {
    let mut c = Vec::new();
    c.extend_from_slice(&0u32.to_be_bytes());
    c.extend_from_slice(b"vide");
    c.extend_from_slice(&[0u8; 12]);
    c.extend_from_slice(b"VideoHandler\0");
    make_full_box(b"hdlr", 0, 0, &c)
}

fn build_vmhd() -> Vec<u8> {
    let mut c = Vec::new();
    c.extend_from_slice(&0u16.to_be_bytes());
    c.extend_from_slice(&[0u8; 6]);
    make_full_box(b"vmhd", 0, 1, &c)
}

fn build_dinf() -> Vec<u8> {
    let mut dref_content = Vec::new();
    dref_content.extend_from_slice(&1u32.to_be_bytes());
    let url = make_full_box(b"url ", 0, 1, &[]);
    dref_content.extend_from_slice(&url);
    let dref = make_full_box(b"dref", 0, 0, &dref_content);
    make_box(b"dinf", &[&dref])
}

fn build_stts(sample_count: u32) -> Vec<u8> {
    let mut c = Vec::new();
    c.extend_from_slice(&1u32.to_be_bytes());
    c.extend_from_slice(&sample_count.to_be_bytes());
    c.extend_from_slice(&1u32.to_be_bytes());
    make_full_box(b"stts", 0, 0, &c)
}

fn build_stsc() -> Vec<u8> {
    let mut c = Vec::new();
    c.extend_from_slice(&1u32.to_be_bytes());
    c.extend_from_slice(&1u32.to_be_bytes());
    c.extend_from_slice(&1u32.to_be_bytes());
    c.extend_from_slice(&1u32.to_be_bytes());
    make_full_box(b"stsc", 0, 0, &c)
}

fn build_stsz(sizes: &[u32]) -> Vec<u8> {
    let mut c = Vec::new();
    c.extend_from_slice(&0u32.to_be_bytes());
    c.extend_from_slice(&(sizes.len() as u32).to_be_bytes());
    for &s in sizes {
        c.extend_from_slice(&s.to_be_bytes());
    }
    make_full_box(b"stsz", 0, 0, &c)
}

fn build_stco_with_sizes(mdat_data_offset: u32, sizes: &[u32]) -> Vec<u8> {
    let mut c = Vec::new();
    c.extend_from_slice(&(sizes.len() as u32).to_be_bytes());
    let mut offset = mdat_data_offset;
    for &size in sizes {
        c.extend_from_slice(&offset.to_be_bytes());
        offset += size;
    }
    make_full_box(b"stco", 0, 0, &c)
}

fn build_stss(sync_samples: &[u32]) -> Vec<u8> {
    let mut c = Vec::new();
    c.extend_from_slice(&(sync_samples.len() as u32).to_be_bytes());
    for &s in sync_samples {
        c.extend_from_slice(&s.to_be_bytes());
    }
    make_full_box(b"stss", 0, 0, &c)
}

fn build_avcc(sps: &[u8], pps: &[u8]) -> Vec<u8> {
    let mut c = Vec::new();
    c.push(1);
    if sps.len() >= 4 {
        c.push(sps[1]);
        c.push(sps[2]);
        c.push(sps[3]);
    } else {
        c.extend_from_slice(&[66, 0, 30]);
    }
    c.push(0xFF);
    c.push(0xE1);
    c.extend_from_slice(&(sps.len() as u16).to_be_bytes());
    c.extend_from_slice(sps);
    c.push(1);
    c.extend_from_slice(&(pps.len() as u16).to_be_bytes());
    c.extend_from_slice(pps);
    make_box_raw(b"avcC", &c)
}

fn build_avc1(width: u16, height: u16, avcc: &[u8]) -> Vec<u8> {
    let mut c = Vec::new();
    c.extend_from_slice(&[0u8; 6]);
    c.extend_from_slice(&1u16.to_be_bytes());
    c.extend_from_slice(&[0u8; 16]);
    c.extend_from_slice(&width.to_be_bytes());
    c.extend_from_slice(&height.to_be_bytes());
    c.extend_from_slice(&0x00480000u32.to_be_bytes());
    c.extend_from_slice(&0x00480000u32.to_be_bytes());
    c.extend_from_slice(&0u32.to_be_bytes());
    c.extend_from_slice(&1u16.to_be_bytes());
    c.extend_from_slice(&[0u8; 32]);
    c.extend_from_slice(&0x0018u16.to_be_bytes());
    c.extend_from_slice(&0xFFFFu16.to_be_bytes());
    c.extend_from_slice(avcc);
    make_box_raw(b"avc1", &c)
}

fn strip_start_code(data: &[u8]) -> &[u8] {
    data.strip_prefix(&[0, 0, 0, 1][..])
        .or_else(|| data.strip_prefix(&[0, 0, 1][..]))
        .unwrap_or(data)
}
