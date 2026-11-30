//! Terminal inline graphics engine (Kitty Graphics Protocol & iTerm2 OSC 1337)
//! with pure-Rust base64/PNG encoding, env detection, and per-frame diffing.
//!
//! Zero external crate dependencies. Emits nothing when disabled, piped, inside
//! `tmux`/`screen`, or on `TERM=dumb`, allowing seamless fallback to Unicode
//! half-block pixel sprites.

use super::swarm_art::{SPRITE_VARIANT_STRIDE, SpriteKey, SpritePlacement, rasterize_sprite_rgba};
use super::terminal::mark_kitty_gfx_active;
use std::collections::{HashMap, HashSet};
use std::io::{self, IsTerminal, Write};

/// Kitty Graphics Protocol base image ID offset (`100_000 + ...`).
const KITTY_IMAGE_ID_BASE: u32 = 100_000;
/// Maximum payload bytes per Kitty graphics escape chunk.
const KITTY_CHUNK_BYTES: usize = 4096;

/// Supported inline terminal graphics protocols.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphicsProtocol {
    Kitty,
    ITerm2,
}

/// Detects the active terminal graphics protocol from environment variables and
/// whether `stdout` is an interactive TTY.
pub fn detect_protocol() -> Option<GraphicsProtocol> {
    detect_protocol_with(io::stdout().is_terminal(), |k| std::env::var(k).ok())
}

/// Pure environment-based protocol detector (testable without mutating process env).
pub fn detect_protocol_with<F>(is_tty: bool, mut env: F) -> Option<GraphicsProtocol>
where
    F: FnMut(&str) -> Option<String>,
{
    if !is_tty {
        return None;
    }

    if let Some(no_gfx) = env("AGENT_MONITOR_NO_GRAPHICS") {
        let v = no_gfx.trim().to_ascii_lowercase();
        if matches!(v.as_str(), "1" | "true" | "yes" | "on") {
            return None;
        }
    }

    let term = env("TERM").unwrap_or_default().trim().to_ascii_lowercase();
    if term == "dumb" {
        return None;
    }

    if let Some(override_proto) = env("AGENT_MONITOR_GRAPHICS") {
        match override_proto.trim().to_ascii_lowercase().as_str() {
            "none" | "halfblock" | "half-block" | "off" | "0" | "false" => return None,
            "kitty" => return Some(GraphicsProtocol::Kitty),
            "iterm2" | "iterm" => return Some(GraphicsProtocol::ITerm2),
            "" => {}
            _ => return None,
        }
    }

    // Multiplexers swallow graphics escapes unless explicitly configured.
    let non_empty = |v: Option<String>| v.is_some_and(|s| !s.trim().is_empty());
    if non_empty(env("TMUX")) || non_empty(env("STY")) {
        return None;
    }

    let term_program = env("TERM_PROGRAM")
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();

    if non_empty(env("KITTY_WINDOW_ID"))
        || non_empty(env("GHOSTTY_RESOURCES_DIR"))
        || non_empty(env("WEZTERM_EXECUTABLE"))
        || non_empty(env("WEZTERM_PANE"))
        || non_empty(env("KONSOLE_VERSION"))
        || term.contains("kitty")
        || term.contains("ghostty")
        || matches!(term_program.as_str(), "ghostty" | "wezterm" | "kitty")
    {
        return Some(GraphicsProtocol::Kitty);
    }

    if term_program == "iterm.app" {
        return Some(GraphicsProtocol::ITerm2);
    }

    None
}

// ---------------------------------------------------------------------------
// Pure-Rust Base64, CRC32, Adler32, and minimal RGBA -> PNG encoder
// ---------------------------------------------------------------------------

const BASE64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard RFC 4648 base64 encoder with `=` padding.
pub fn encode_base64(input: &[u8]) -> String {
    let out_len = input.len().div_ceil(3) * 4;
    let mut out = String::with_capacity(out_len);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = chunk.get(1).copied().map(u32::from).unwrap_or(0);
        let b2 = chunk.get(2).copied().map(u32::from).unwrap_or(0);
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(BASE64_TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(BASE64_TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(BASE64_TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(BASE64_TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

const fn make_crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut j = 0;
        while j < 8 {
            c = if (c & 1) != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            j += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

const CRC32_TABLE: [u32; 256] = make_crc32_table();

/// IEEE 802.3 CRC32 used by PNG chunks.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        let idx = ((crc ^ u32::from(b)) & 0xFF) as usize;
        crc = CRC32_TABLE[idx] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// Adler-32 checksum used by zlib streams inside PNG `IDAT` chunks.
pub fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65_521;
    let mut s1 = 1u32;
    let mut s2 = 0u32;
    for &b in data {
        s1 = (s1 + u32::from(b)) % MOD_ADLER;
        s2 = (s2 + s1) % MOD_ADLER;
    }
    (s2 << 16) | s1
}

fn write_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    let len = u32::try_from(data.len()).expect("PNG chunk fits in u32");
    out.extend_from_slice(&len.to_be_bytes());
    let crc_start = out.len();
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let checksum = crc32(&out[crc_start..]);
    out.extend_from_slice(&checksum.to_be_bytes());
}

/// Encodes an RGBA8888 buffer into a valid uncompressed RGBA PNG (`color_type=6`).
pub fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let row_bytes = (width as usize) * 4;
    assert_eq!(
        rgba.len(),
        row_bytes * (height as usize),
        "RGBA buffer length must match width * height * 4"
    );

    let raw_len = (row_bytes + 1) * (height as usize);
    let mut raw = Vec::with_capacity(raw_len);
    for row in rgba.chunks_exact(row_bytes) {
        raw.push(0); // Filter type 0 (None)
        raw.extend_from_slice(row);
    }

    // Zlib stream with stored (uncompressed) DEFLATE blocks.
    let block_count = raw.len().max(1).div_ceil(u16::MAX as usize);
    let mut zlib = Vec::with_capacity(2 + raw.len() + block_count * 5 + 4);
    zlib.push(0x78); // CM=8 (DEFLATE), CINFO=7 (32K window)
    zlib.push(0x01); // FCHECK valid for 0x7801 (0x7801 % 31 == 0), FLEVEL=0
    if raw.is_empty() {
        zlib.push(0x01);
        zlib.extend_from_slice(&0u16.to_le_bytes());
        zlib.extend_from_slice(&(!0u16).to_le_bytes());
    } else {
        let mut offset = 0;
        while offset < raw.len() {
            let chunk_len = (raw.len() - offset).min(u16::MAX as usize);
            let is_last = offset + chunk_len == raw.len();
            zlib.push(u8::from(is_last));
            let len16 = chunk_len as u16;
            zlib.extend_from_slice(&len16.to_le_bytes());
            zlib.extend_from_slice(&(!len16).to_le_bytes());
            zlib.extend_from_slice(&raw[offset..offset + chunk_len]);
            offset += chunk_len;
        }
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = Vec::with_capacity(8 + 25 + 12 + zlib.len() + 12);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // Bit depth
    ihdr[9] = 6; // Color type: RGBA
    ihdr[10] = 0; // Compression: deflate
    ihdr[11] = 0; // Filter: adaptive
    ihdr[12] = 0; // Interlace: none
    write_png_chunk(&mut png, b"IHDR", &ihdr);
    write_png_chunk(&mut png, b"IDAT", &zlib);
    write_png_chunk(&mut png, b"IEND", &[]);
    png
}

// ---------------------------------------------------------------------------
// Deterministic Kitty IDs & GfxSession state machine
// ---------------------------------------------------------------------------

/// Deterministic Kitty Graphics Protocol image ID (`>= 100_000`) for a sprite key.
pub const fn kitty_image_id(key: SpriteKey) -> u32 {
    KITTY_IMAGE_ID_BASE
        + key.palette.slot_index() * SPRITE_VARIANT_STRIDE
        + key.variant.slot_index()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveKitty {
    placement: SpritePlacement,
    image_id: u32,
    placement_id: u32,
}

#[derive(Debug, Clone)]
struct CachedPng {
    raw: Vec<u8>,
    b64: String,
}

/// Stateful inline terminal graphics session that diffs per-frame sprite
/// placements against what is currently displayed on screen.
pub struct GfxSession<W: Write> {
    writer: W,
    protocol: Option<GraphicsProtocol>,
    last_viewport: Option<(u16, u16)>,
    uploaded_kitty: HashSet<SpriteKey>,
    active_kitty: Vec<ActiveKitty>,
    next_pid: u32,
    png_cache: HashMap<SpriteKey, CachedPng>,
    active_iterm: Vec<SpritePlacement>,
    kitty_emitted: bool,
}

impl<W: Write> GfxSession<W> {
    /// Detects the active graphics protocol from the environment for `writer`.
    pub fn detect(writer: W) -> Self {
        Self::with_protocol(writer, detect_protocol())
    }

    /// Creates a graphics session pinned to a specific protocol (useful in tests).
    pub fn with_protocol(writer: W, protocol: Option<GraphicsProtocol>) -> Self {
        Self {
            writer,
            protocol,
            last_viewport: None,
            uploaded_kitty: HashSet::new(),
            active_kitty: Vec::new(),
            next_pid: 1,
            png_cache: HashMap::new(),
            active_iterm: Vec::new(),
            kitty_emitted: false,
        }
    }

    /// Returns `true` when an inline terminal graphics protocol is active.
    pub fn is_active(&self) -> bool {
        self.protocol.is_some()
    }

    /// Returns the detected protocol, if any.
    pub fn protocol(&self) -> Option<GraphicsProtocol> {
        self.protocol
    }

    /// Borrowed access to the underlying writer (useful in tests).
    pub fn writer(&self) -> &W {
        &self.writer
    }

    fn alloc_pid(&mut self) -> u32 {
        let pid = self.next_pid;
        self.next_pid = self.next_pid.wrapping_add(1).max(1);
        pid
    }

    /// Synchronizes displayed sprites with `placements` for `viewport`.
    ///
    /// Emits zero bytes when `viewport` and `placements` are unchanged.
    pub fn sync(&mut self, viewport: (u16, u16), placements: &[SpritePlacement]) -> io::Result<()> {
        match self.protocol {
            None => Ok(()),
            Some(GraphicsProtocol::Kitty) => self.sync_kitty(viewport, placements),
            Some(GraphicsProtocol::ITerm2) => self.sync_iterm(viewport, placements),
        }
    }

    /// Removes all displayed sprites and frees uploaded graphics state before exiting.
    pub fn clear_all(&mut self) -> io::Result<()> {
        match self.protocol {
            None => Ok(()),
            Some(GraphicsProtocol::Kitty) => {
                if self.kitty_emitted
                    || !self.active_kitty.is_empty()
                    || !self.uploaded_kitty.is_empty()
                {
                    let mut buf = Vec::with_capacity(64);
                    begin_sync_frame(&mut buf);
                    buf.extend_from_slice(b"\x1b_Ga=d,d=A,q=2\x1b\\");
                    end_sync_frame(&mut buf);
                    self.writer.write_all(&buf)?;
                    self.writer.flush()?;
                }
                self.active_kitty.clear();
                self.uploaded_kitty.clear();
                self.last_viewport = None;
                self.kitty_emitted = false;
                super::terminal::clear_kitty_gfx_active();
                Ok(())
            }
            Some(GraphicsProtocol::ITerm2) => {
                if !self.active_iterm.is_empty() {
                    let mut buf = Vec::with_capacity(128);
                    begin_sync_frame(&mut buf);
                    for old in &self.active_iterm {
                        clear_cells_with_spaces(&mut buf, old.col, old.row, old.cols, old.rows);
                    }
                    end_sync_frame(&mut buf);
                    self.writer.write_all(&buf)?;
                    self.writer.flush()?;
                }
                self.active_iterm.clear();
                self.last_viewport = None;
                Ok(())
            }
        }
    }

    fn sync_kitty(
        &mut self,
        viewport: (u16, u16),
        placements: &[SpritePlacement],
    ) -> io::Result<()> {
        let resized = self.last_viewport != Some(viewport);
        if !resized
            && self.active_kitty.len() == placements.len()
            && self
                .active_kitty
                .iter()
                .zip(placements)
                .all(|(a, p)| a.placement == *p)
        {
            return Ok(());
        }

        let mut buf = Vec::with_capacity(1024);
        begin_sync_frame(&mut buf);

        let mut next_active = Vec::with_capacity(placements.len());
        let mut to_place: Vec<ActiveKitty> = Vec::new();

        if resized {
            if !self.active_kitty.is_empty() {
                buf.extend_from_slice(b"\x1b_Ga=d,d=a,q=2\x1b\\");
                self.active_kitty.clear();
            }
            for &p in placements {
                let entry = ActiveKitty {
                    placement: p,
                    image_id: kitty_image_id(p.sprite),
                    placement_id: self.alloc_pid(),
                };
                next_active.push(entry);
                to_place.push(entry);
            }
        } else {
            // Retain unchanged placements in place; delete only stale ones (lowercase d=i
            // keeps the uploaded image cached in the terminal).
            let mut reused = vec![false; self.active_kitty.len()];
            for &p in placements {
                if let Some(pos) = self
                    .active_kitty
                    .iter()
                    .enumerate()
                    .position(|(idx, a)| !reused[idx] && a.placement == p)
                {
                    reused[pos] = true;
                    next_active.push(self.active_kitty[pos]);
                } else {
                    let entry = ActiveKitty {
                        placement: p,
                        image_id: kitty_image_id(p.sprite),
                        placement_id: self.alloc_pid(),
                    };
                    next_active.push(entry);
                    to_place.push(entry);
                }
            }
            for (idx, old) in self.active_kitty.iter().enumerate() {
                if !reused[idx] {
                    write!(
                        buf,
                        "\x1b_Ga=d,d=i,i={},p={},q=2\x1b\\",
                        old.image_id, old.placement_id
                    )?;
                }
            }
        }

        for entry in &to_place {
            let key = entry.placement.sprite;
            if self.uploaded_kitty.insert(key) {
                write_kitty_upload(&mut buf, entry.image_id, key)?;
            }
        }

        for entry in &to_place {
            let p = entry.placement;
            write!(
                buf,
                "\x1b[{};{}H\x1b_Ga=p,i={},p={},c={},r={},C=1,q=2\x1b\\",
                p.row + 1,
                p.col + 1,
                entry.image_id,
                entry.placement_id,
                p.cols,
                p.rows
            )?;
        }

        end_sync_frame(&mut buf);
        self.writer.write_all(&buf)?;
        self.writer.flush()?;

        self.last_viewport = Some(viewport);
        self.active_kitty = next_active;
        if !self.kitty_emitted && (!self.uploaded_kitty.is_empty() || !self.active_kitty.is_empty())
        {
            self.kitty_emitted = true;
            mark_kitty_gfx_active();
        }
        Ok(())
    }

    fn sync_iterm(
        &mut self,
        viewport: (u16, u16),
        placements: &[SpritePlacement],
    ) -> io::Result<()> {
        let resized = self.last_viewport != Some(viewport);
        if !resized
            && self.active_iterm.len() == placements.len()
            && self.active_iterm == placements
        {
            return Ok(());
        }

        let mut buf = Vec::with_capacity(1024);
        begin_sync_frame(&mut buf);

        // Collect cells currently occupied by new placements so we only clear truly vacated cells.
        let mut occupied_cells: HashSet<(u16, u16)> = HashSet::new();
        for p in placements {
            for r in 0..p.rows {
                for c in 0..p.cols {
                    occupied_cells.insert((p.col + c, p.row + r));
                }
            }
        }

        for old in &self.active_iterm {
            for r in 0..old.rows {
                for c in 0..old.cols {
                    let cell = (old.col + c, old.row + r);
                    if resized || !occupied_cells.contains(&cell) {
                        write!(buf, "\x1b[{};{}H ", cell.1 + 1, cell.0 + 1)?;
                    }
                }
            }
        }

        let to_draw: Vec<SpritePlacement> = if resized {
            placements.to_vec()
        } else {
            placements
                .iter()
                .copied()
                .filter(|p| !self.active_iterm.contains(p))
                .collect()
        };

        for p in to_draw {
            let cached = self.png_cache.entry(p.sprite).or_insert_with(|| {
                let sprite = rasterize_sprite_rgba(p.sprite);
                let raw = encode_rgba_png(sprite.width, sprite.height, &sprite.rgba);
                let b64 = encode_base64(&raw);
                CachedPng { raw, b64 }
            });
            write!(
                buf,
                "\x1b[{};{}H\x1b]1337;File=inline=1;width={};height={};preserveAspectRatio=1;size={}:{}\x07",
                p.row + 1,
                p.col + 1,
                p.cols,
                p.rows,
                cached.raw.len(),
                cached.b64
            )?;
        }

        end_sync_frame(&mut buf);
        self.writer.write_all(&buf)?;
        self.writer.flush()?;

        self.last_viewport = Some(viewport);
        self.active_iterm = placements.to_vec();
        Ok(())
    }
}

fn begin_sync_frame(buf: &mut Vec<u8>) {
    // Save cursor (DECSC) + begin synchronized update.
    buf.extend_from_slice(b"\x1b7\x1b[?2026h");
}

fn end_sync_frame(buf: &mut Vec<u8>) {
    // End synchronized update + restore cursor (DECRC).
    buf.extend_from_slice(b"\x1b[?2026l\x1b8");
}

fn clear_cells_with_spaces(buf: &mut Vec<u8>, col: u16, row: u16, cols: u16, rows: u16) {
    let spaces = " ".repeat(cols as usize);
    for r in 0..rows {
        let _ = write!(buf, "\x1b[{};{}H{}", row + 1 + r, col + 1, spaces);
    }
}

fn write_kitty_upload(buf: &mut Vec<u8>, image_id: u32, key: SpriteKey) -> io::Result<()> {
    let sprite = rasterize_sprite_rgba(key);
    let b64 = encode_base64(&sprite.rgba);
    let bytes = b64.as_bytes();
    let total_chunks = bytes.len().max(1).div_ceil(KITTY_CHUNK_BYTES);
    for (idx, chunk) in bytes.chunks(KITTY_CHUNK_BYTES).enumerate() {
        let is_first = idx == 0;
        let is_last = idx + 1 == total_chunks;
        let more = u8::from(!is_last);
        if is_first && is_last {
            write!(
                buf,
                "\x1b_Ga=t,f=32,s={},v={},i={},q=2;",
                sprite.width, sprite.height, image_id
            )?;
        } else if is_first {
            write!(
                buf,
                "\x1b_Ga=t,f=32,s={},v={},i={},q=2,m={more};",
                sprite.width, sprite.height, image_id
            )?;
        } else {
            write!(buf, "\x1b_Gm={more};")?;
        }
        buf.extend_from_slice(chunk);
        buf.extend_from_slice(b"\x1b\\");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::swarm_art::{PaletteKey, PaletteTone, SpriteVariant};
    use std::collections::HashMap;

    fn env_from(pairs: &[(&str, &str)]) -> impl FnMut(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |k| map.get(k).cloned()
    }

    fn sample_placement(col: u16, row: u16, variant: SpriteVariant) -> SpritePlacement {
        SpritePlacement {
            col,
            row,
            cols: if variant.is_mini() { 2 } else { 5 },
            rows: if variant.is_mini() { 1 } else { 2 },
            sprite: SpriteKey {
                variant,
                palette: PaletteKey::Queen,
            },
        }
    }

    #[test]
    fn env_detection_guards_and_protocols() {
        // Non-TTY always disabled.
        assert_eq!(
            detect_protocol_with(false, env_from(&[("KITTY_WINDOW_ID", "1")])),
            None
        );
        // TERM=dumb disabled even when GHOSTTY_RESOURCES_DIR is inherited.
        assert_eq!(
            detect_protocol_with(
                true,
                env_from(&[
                    ("GHOSTTY_RESOURCES_DIR", "/Applications/Ghostty.app"),
                    ("TERM", "dumb"),
                ]),
            ),
            None
        );
        // AGENT_MONITOR_NO_GRAPHICS=1 disables.
        assert_eq!(
            detect_protocol_with(
                true,
                env_from(&[("KITTY_WINDOW_ID", "1"), ("AGENT_MONITOR_NO_GRAPHICS", "1"),]),
            ),
            None
        );
        // AGENT_MONITOR_GRAPHICS=none|halfblock disables.
        assert_eq!(
            detect_protocol_with(
                true,
                env_from(&[
                    ("KITTY_WINDOW_ID", "1"),
                    ("AGENT_MONITOR_GRAPHICS", "halfblock"),
                ]),
            ),
            None
        );
        // TMUX/STY disables auto-detection.
        assert_eq!(
            detect_protocol_with(
                true,
                env_from(&[("KITTY_WINDOW_ID", "1"), ("TMUX", "/tmp/tmux-1000/default")]),
            ),
            None
        );
        assert_eq!(
            detect_protocol_with(
                true,
                env_from(&[("TERM_PROGRAM", "iTerm.app"), ("STY", "1234.pts-0")]),
            ),
            None
        );
        // Kitty family auto-detection.
        assert_eq!(
            detect_protocol_with(true, env_from(&[("KITTY_WINDOW_ID", "42")])),
            Some(GraphicsProtocol::Kitty)
        );
        assert_eq!(
            detect_protocol_with(
                true,
                env_from(&[
                    ("GHOSTTY_RESOURCES_DIR", "/ghostty"),
                    ("TERM", "xterm-ghostty")
                ]),
            ),
            Some(GraphicsProtocol::Kitty)
        );
        assert_eq!(
            detect_protocol_with(true, env_from(&[("WEZTERM_PANE", "0")])),
            Some(GraphicsProtocol::Kitty)
        );
        assert_eq!(
            detect_protocol_with(true, env_from(&[("KONSOLE_VERSION", "240200")])),
            Some(GraphicsProtocol::Kitty)
        );
        // iTerm2 auto-detection; vscode not auto-enabled unless explicitly requested.
        assert_eq!(
            detect_protocol_with(true, env_from(&[("TERM_PROGRAM", "iTerm.app")])),
            Some(GraphicsProtocol::ITerm2)
        );
        assert_eq!(
            detect_protocol_with(true, env_from(&[("TERM_PROGRAM", "vscode")])),
            None
        );
        assert_eq!(
            detect_protocol_with(
                true,
                env_from(&[
                    ("TERM_PROGRAM", "vscode"),
                    ("AGENT_MONITOR_GRAPHICS", "iterm2"),
                ]),
            ),
            Some(GraphicsProtocol::ITerm2)
        );
    }

    #[test]
    fn base64_matches_rfc4648_vectors() {
        assert_eq!(encode_base64(b""), "");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");
        assert_eq!(encode_base64(b"foo"), "Zm9v");
        assert_eq!(encode_base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn png_encoder_produces_valid_signature_ihdr_idat_iend_with_valid_crcs() {
        let sprite = rasterize_sprite_rgba(SpriteKey {
            variant: SpriteVariant::QueenWaiting,
            palette: PaletteKey::Queen,
        });
        let png = encode_rgba_png(sprite.width, sprite.height, &sprite.rgba);
        assert_eq!(&png[0..8], b"\x89PNG\r\n\x1a\n");

        let mut offset = 8;
        let mut tags = Vec::new();
        while offset < png.len() {
            let len = u32::from_be_bytes(png[offset..offset + 4].try_into().unwrap()) as usize;
            let tag = &png[offset + 4..offset + 8];
            let data = &png[offset + 8..offset + 8 + len];
            let expected_crc =
                u32::from_be_bytes(png[offset + 8 + len..offset + 12 + len].try_into().unwrap());
            let actual_crc = crc32(&png[offset + 4..offset + 8 + len]);
            assert_eq!(actual_crc, expected_crc, "bad CRC on {:?}", tag);
            if tag == b"IHDR" {
                assert_eq!(len, 13);
                assert_eq!(u32::from_be_bytes(data[0..4].try_into().unwrap()), 80);
                assert_eq!(u32::from_be_bytes(data[4..8].try_into().unwrap()), 64);
                assert_eq!(data[8], 8);
                assert_eq!(data[9], 6);
            }
            tags.push(tag.to_vec());
            offset += 12 + len;
        }
        assert_eq!(
            tags,
            vec![b"IHDR".to_vec(), b"IDAT".to_vec(), b"IEND".to_vec()]
        );
    }

    #[test]
    fn kitty_uploads_once_skips_unchanged_frames_diffs_and_clears() {
        let mut gfx = GfxSession::with_protocol(Vec::<u8>::new(), Some(GraphicsProtocol::Kitty));
        let p0 = sample_placement(4, 5, SpriteVariant::QueenWorking0);
        let worker_p = SpritePlacement {
            col: 42,
            row: 5,
            cols: 5,
            rows: 2,
            sprite: SpriteKey {
                variant: SpriteVariant::WorkerWorking0,
                palette: PaletteKey::Worker {
                    index: 1,
                    tone: PaletteTone::Vibrant,
                },
            },
        };

        // Frame 1: uploads both sprites and places both inside ESC 7 + ?2026h ... ?2026l + ESC 8.
        gfx.sync((100, 30), &[p0, worker_p]).unwrap();
        let out1 = String::from_utf8(gfx.writer().clone()).unwrap();
        assert!(out1.starts_with("\x1b7\x1b[?2026h"));
        assert!(out1.ends_with("\x1b[?2026l\x1b8"));
        assert_eq!(out1.matches("a=t,f=32,s=80,v=64").count(), 2);
        assert!(out1.contains("\x1b[6;5H\x1b_Ga=p,i="));
        assert!(out1.contains(",c=5,r=2,C=1,q=2\x1b\\"));

        // Frame 2: identical viewport & placements -> 0 bytes emitted.
        let len_after_f1 = gfx.writer().len();
        gfx.sync((100, 30), &[p0, worker_p]).unwrap();
        assert_eq!(gfx.writer().len(), len_after_f1);

        // Frame 3: queen flutters to QueenWorking1; worker stays -> deletes only queen's old placement
        // with lowercase d=i (keeps upload cache), uploads QueenWorking1, leaves worker untouched.
        let p1 = sample_placement(4, 5, SpriteVariant::QueenWorking1);
        gfx.sync((100, 30), &[p1, worker_p]).unwrap();
        let out3 = String::from_utf8(gfx.writer()[len_after_f1..].to_vec()).unwrap();
        assert_eq!(out3.matches("a=t,f=32").count(), 1);
        assert_eq!(out3.matches("a=d,d=i").count(), 1);
        assert_eq!(out3.matches("a=p,i=").count(), 1);

        // Frame 4: switch back to QueenWorking0 -> NO re-upload because image is cached!
        let len_after_f3 = gfx.writer().len();
        gfx.sync((100, 30), &[p0, worker_p]).unwrap();
        let out4 = String::from_utf8(gfx.writer()[len_after_f3..].to_vec()).unwrap();
        assert_eq!(out4.matches("a=t,f=32").count(), 0);
        assert_eq!(out4.matches("a=p,i=").count(), 1);

        // Frame 5: viewport resize -> deletes all placements with lowercase d=a (retaining uploads) and re-places.
        let len_after_f4 = gfx.writer().len();
        gfx.sync((120, 35), &[p0, worker_p]).unwrap();
        let out5 = String::from_utf8(gfx.writer()[len_after_f4..].to_vec()).unwrap();
        assert!(out5.contains("\x1b_Ga=d,d=a,q=2\x1b\\"));
        assert_eq!(out5.matches("a=t,f=32").count(), 0);
        assert_eq!(out5.matches("a=p,i=").count(), 2);

        // clear_all emits uppercase d=A cleanup inside sync frame.
        let len_after_f5 = gfx.writer().len();
        gfx.clear_all().unwrap();
        let out_clear = String::from_utf8(gfx.writer()[len_after_f5..].to_vec()).unwrap();
        assert!(out_clear.contains("\x1b_Ga=d,d=A,q=2\x1b\\"));
    }

    #[test]
    fn iterm2_emits_osc1337_skips_unchanged_and_clears_vacated_cells() {
        let mut gfx = GfxSession::with_protocol(Vec::<u8>::new(), Some(GraphicsProtocol::ITerm2));
        let p0 = sample_placement(4, 5, SpriteVariant::QueenWaiting);
        gfx.sync((100, 30), &[p0]).unwrap();
        let out1 = String::from_utf8(gfx.writer().clone()).unwrap();
        assert!(out1.starts_with("\x1b7\x1b[?2026h"));
        assert!(out1.contains(
            "\x1b[6;5H\x1b]1337;File=inline=1;width=5;height=2;preserveAspectRatio=1;size="
        ));
        assert!(out1.contains("\x07"));
        assert!(out1.ends_with("\x1b[?2026l\x1b8"));

        // Identical frame emits 0 bytes.
        let len_after_f1 = gfx.writer().len();
        gfx.sync((100, 30), &[p0]).unwrap();
        assert_eq!(gfx.writer().len(), len_after_f1);

        // Removing placements (e.g. help overlay opened) clears vacated cells with spaces.
        gfx.sync((100, 30), &[]).unwrap();
        let out2 = String::from_utf8(gfx.writer()[len_after_f1..].to_vec()).unwrap();
        assert!(out2.contains("\x1b[6;5H "));
        assert!(out2.contains("\x1b[7;9H "));
        assert!(!out2.contains("1337;File="));
    }

    #[test]
    fn disabled_session_emits_nothing() {
        let mut gfx = GfxSession::with_protocol(Vec::<u8>::new(), None);
        assert!(!gfx.is_active());
        let p0 = sample_placement(4, 5, SpriteVariant::QueenWaiting);
        gfx.sync((100, 30), &[p0]).unwrap();
        gfx.clear_all().unwrap();
        assert!(gfx.writer().is_empty());
    }
}
