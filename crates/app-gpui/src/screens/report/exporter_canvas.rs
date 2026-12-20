//! Low-level RGBA raster canvas + 5x7 bitmap font and PDF 1.4 vector primitives for sharp 0px exports.

use std::fmt::Write as _;

/// Maps Unicode Latin/punctuation characters to clean printable ASCII for built-in PDF/bitmap fonts.
pub fn to_ascii_safe(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            ' '..='~' => out.push(ch),
            '\u{2014}' | '\u{2013}' => out.push('-'),
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201C}' | '\u{201D}' => out.push('"'),
            '\u{00B7}' | '\u{2022}' => out.push('*'),
            '\u{2192}' => out.push_str("->"),
            '\u{00E9}' | '\u{00E8}' | '\u{00EA}' | '\u{00EB}' => out.push('e'),
            '\u{00E0}' | '\u{00E1}' | '\u{00E2}' | '\u{00E4}' => out.push('a'),
            '\u{00EE}' | '\u{00EF}' | '\u{00ED}' => out.push('i'),
            '\u{00F4}' | '\u{00F6}' | '\u{00F3}' => out.push('o'),
            '\u{00F9}' | '\u{00FB}' | '\u{00FC}' | '\u{00FA}' => out.push('u'),
            '\u{00E7}' => out.push('c'),
            '\n' | '\r' | '\t' => out.push(' '),
            _ => out.push(' '),
        }
    }
    out
}

pub fn truncate_chars(input: &str, max_chars: usize) -> String {
    let safe = to_ascii_safe(input);
    let mut chars = safe.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() && max_chars > 3 {
        let head: String = collected.chars().take(max_chars - 3).collect();
        format!("{head}...")
    } else {
        collected
    }
}

/// Crisp RGBA pixel canvas for PNG summary snapshots.
pub struct PixelCanvas {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl PixelCanvas {
    pub fn new(width: u32, height: u32, bg: [u8; 4]) -> Self {
        let len = (width as usize) * (height as usize) * 4;
        let mut data = Vec::with_capacity(len);
        for _ in 0..(width as usize * height as usize) {
            data.extend_from_slice(&bg);
        }
        Self {
            width,
            height,
            data,
        }
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: [u8; 4]) {
        if w <= 0 || h <= 0 {
            return;
        }
        let x0 = x.max(0) as u32;
        let y0 = y.max(0) as u32;
        let x1 = ((x + w).max(0) as u32).min(self.width);
        let y1 = ((y + h).max(0) as u32).min(self.height);
        for py in y0..y1 {
            let row = (py * self.width) as usize;
            for px in x0..x1 {
                let idx = (row + px as usize) * 4;
                self.data[idx..idx + 4].copy_from_slice(&color);
            }
        }
    }

    pub fn stroke_rect(&mut self, x: i32, y: i32, w: i32, h: i32, thickness: i32, color: [u8; 4]) {
        self.fill_rect(x, y, w, thickness, color);
        self.fill_rect(x, y + h - thickness, w, thickness, color);
        self.fill_rect(x, y, thickness, h, color);
        self.fill_rect(x + w - thickness, y, thickness, h, color);
    }

    pub fn draw_text(&mut self, mut x: i32, y: i32, text: &str, scale: i32, color: [u8; 4]) {
        let step = 6 * scale;
        for ch in to_ascii_safe(text).chars() {
            let glyph = glyph_5x7(ch);
            for (row_idx, row_bits) in glyph.iter().enumerate() {
                for col_idx in 0..5 {
                    if (row_bits >> (4 - col_idx)) & 1 == 1 {
                        self.fill_rect(
                            x + col_idx * scale,
                            y + (row_idx as i32) * scale,
                            scale,
                            scale,
                            color,
                        );
                    }
                }
            }
            x += step;
        }
    }

    pub fn draw_text_right(
        &mut self,
        right_x: i32,
        y: i32,
        text: &str,
        scale: i32,
        color: [u8; 4],
    ) {
        let safe = to_ascii_safe(text);
        let w = (safe.chars().count() as i32) * 6 * scale;
        self.draw_text(right_x - w, y, &safe, scale, color);
    }

    pub fn encode_png(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder
                .write_header()
                .map_err(|e| format!("png header: {e}"))?;
            writer
                .write_image_data(&self.data)
                .map_err(|e| format!("png data: {e}"))?;
        }
        Ok(out)
    }
}

/// Minimal pure-Rust multi-page PDF 1.4 writer (A4: 595 x 842 pt, built-in Helvetica fonts).
pub struct PdfBuilder {
    pub page_width: f32,
    pub page_height: f32,
    pages: Vec<String>,
    current: String,
}

impl PdfBuilder {
    pub fn new_a4() -> Self {
        Self {
            page_width: 595.0,
            page_height: 842.0,
            pages: Vec::new(),
            current: String::new(),
        }
    }

    pub fn next_page(&mut self) {
        if !self.current.is_empty() {
            let page = std::mem::take(&mut self.current);
            self.pages.push(page);
        }
    }

    /// Draws a filled rectangle where `top_y` is measured from the top of the page.
    pub fn fill_rect(&mut self, x: f32, top_y: f32, w: f32, h: f32, rgb: (f32, f32, f32)) {
        let y = self.page_height - top_y - h;
        let _ = writeln!(
            self.current,
            "q {:.3} {:.3} {:.3} rg {:.2} {:.2} {:.2} {:.2} re f Q",
            rgb.0, rgb.1, rgb.2, x, y, w, h
        );
    }

    /// Draws a stroked rectangle where `top_y` is measured from the top of the page.
    pub fn stroke_rect(
        &mut self,
        x: f32,
        top_y: f32,
        w: f32,
        h: f32,
        line_w: f32,
        rgb: (f32, f32, f32),
    ) {
        let y = self.page_height - top_y - h;
        let _ = writeln!(
            self.current,
            "q {:.2} w {:.3} {:.3} {:.3} RG {:.2} {:.2} {:.2} {:.2} re S Q",
            line_w, rgb.0, rgb.1, rgb.2, x, y, w, h
        );
    }

    pub fn text(
        &mut self,
        x: f32,
        top_y: f32,
        size: f32,
        bold: bool,
        rgb: (f32, f32, f32),
        text: &str,
    ) {
        let y = self.page_height - top_y;
        let font = if bold { "F2" } else { "F1" };
        let escaped = pdf_escape(&to_ascii_safe(text));
        let _ = writeln!(
            self.current,
            "BT /{font} {size:.1} Tf {:.3} {:.3} {:.3} rg 1 0 0 1 {x:.2} {y:.2} Tm ({escaped}) Tj ET",
            rgb.0, rgb.1, rgb.2
        );
    }

    pub fn text_right(
        &mut self,
        right_x: f32,
        top_y: f32,
        size: f32,
        bold: bool,
        rgb: (f32, f32, f32),
        text: &str,
    ) {
        let safe = to_ascii_safe(text);
        let approx_w = (safe.chars().count() as f32) * size * 0.50;
        self.text(
            (right_x - approx_w).max(24.0),
            top_y,
            size,
            bold,
            rgb,
            &safe,
        );
    }

    pub fn finish(mut self) -> Vec<u8> {
        if !self.current.is_empty() {
            let page = std::mem::take(&mut self.current);
            self.pages.push(page);
        }
        if self.pages.is_empty() {
            self.pages.push(String::new());
        }

        // Object layout:
        // 1: Catalog
        // 2: Pages
        // 3: Font F1 (Helvetica)
        // 4: Font F2 (Helvetica-Bold)
        // 5 + i*2: Page i
        // 6 + i*2: Content stream i
        let page_count = self.pages.len();
        let mut objects: Vec<Vec<u8>> = Vec::with_capacity(4 + page_count * 2);

        objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());

        let kids: String = (0..page_count)
            .map(|i| format!("{} 0 R", 5 + i * 2))
            .collect::<Vec<_>>()
            .join(" ");
        objects
            .push(format!("<< /Type /Pages /Kids [ {kids} ] /Count {page_count} >>").into_bytes());
        objects.push(
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .to_vec(),
        );
        objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec());

        for (i, content) in self.pages.iter().enumerate() {
            let content_obj_num = 6 + i * 2;
            let page_obj = format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.0} {:.0}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {content_obj_num} 0 R >>",
                self.page_width, self.page_height
            );
            objects.push(page_obj.into_bytes());

            let stream_bytes = content.as_bytes();
            let mut stream_obj =
                format!("<< /Length {} >>\nstream\n", stream_bytes.len()).into_bytes();
            stream_obj.extend_from_slice(stream_bytes);
            stream_obj.extend_from_slice(b"\nendstream");
            objects.push(stream_obj);
        }

        let mut pdf = Vec::new();
        pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
        let mut offsets = Vec::with_capacity(objects.len() + 1);
        offsets.push(0usize);

        for (idx, body) in objects.iter().enumerate() {
            offsets.push(pdf.len());
            let obj_id = idx + 1;
            let header = format!("{obj_id} 0 obj\n");
            pdf.extend_from_slice(header.as_bytes());
            pdf.extend_from_slice(body);
            pdf.extend_from_slice(b"\nendobj\n");
        }

        let xref_offset = pdf.len();
        let xref_header = format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len());
        pdf.extend_from_slice(xref_header.as_bytes());
        for off in offsets.iter().skip(1) {
            let line = format!("{off:010} 00000 n \n");
            pdf.extend_from_slice(line.as_bytes());
        }
        let trailer = format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n",
            offsets.len()
        );
        pdf.extend_from_slice(trailer.as_bytes());
        pdf.extend_from_slice(b"%%EOF\n");
        pdf
    }
}

fn pdf_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            _ => out.push(ch),
        }
    }
    out
}

/// Compact crisp 5x7 uppercase/lowercase/punctuation bitmap font.
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        ' ' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        '"' => [0x0A, 0x0A, 0x00, 0x00, 0x00, 0x00, 0x00],
        '#' => [0x0A, 0x1F, 0x0A, 0x0A, 0x1F, 0x0A, 0x00],
        '$' => [0x04, 0x0F, 0x14, 0x0E, 0x05, 0x1E, 0x04],
        '%' => [0x18, 0x19, 0x02, 0x04, 0x08, 0x13, 0x03],
        '&' => [0x0C, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0D],
        '\'' => [0x04, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '*' => [0x00, 0x04, 0x15, 0x0E, 0x15, 0x04, 0x00],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x04, 0x04, 0x08],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        '/' => [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        ':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00],
        ';' => [0x00, 0x0C, 0x0C, 0x00, 0x04, 0x04, 0x08],
        '=' => [0x00, 0x00, 0x1F, 0x00, 0x1F, 0x00, 0x00],
        '?' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        'a' => [0x00, 0x00, 0x0E, 0x01, 0x0F, 0x11, 0x0F],
        'b' => [0x10, 0x10, 0x16, 0x19, 0x11, 0x11, 0x1E],
        'c' => [0x00, 0x00, 0x0E, 0x11, 0x10, 0x11, 0x0E],
        'd' => [0x01, 0x01, 0x0D, 0x13, 0x11, 0x11, 0x0F],
        'e' => [0x00, 0x00, 0x0E, 0x11, 0x1F, 0x10, 0x0E],
        'f' => [0x06, 0x09, 0x08, 0x1E, 0x08, 0x08, 0x08],
        'g' => [0x00, 0x00, 0x0F, 0x11, 0x0F, 0x01, 0x0E],
        'h' => [0x10, 0x10, 0x16, 0x19, 0x11, 0x11, 0x11],
        'i' => [0x04, 0x00, 0x0C, 0x04, 0x04, 0x04, 0x0E],
        'j' => [0x02, 0x00, 0x06, 0x02, 0x02, 0x12, 0x0C],
        'k' => [0x10, 0x10, 0x12, 0x14, 0x18, 0x14, 0x12],
        'l' => [0x0C, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'm' => [0x00, 0x00, 0x1A, 0x15, 0x15, 0x11, 0x11],
        'n' => [0x00, 0x00, 0x16, 0x19, 0x11, 0x11, 0x11],
        'o' => [0x00, 0x00, 0x0E, 0x11, 0x11, 0x11, 0x0E],
        'p' => [0x00, 0x00, 0x1E, 0x11, 0x1E, 0x10, 0x10],
        'q' => [0x00, 0x00, 0x0F, 0x11, 0x0F, 0x01, 0x01],
        'r' => [0x00, 0x00, 0x16, 0x19, 0x10, 0x10, 0x10],
        's' => [0x00, 0x00, 0x0F, 0x10, 0x0E, 0x01, 0x1E],
        't' => [0x08, 0x08, 0x1E, 0x08, 0x08, 0x09, 0x06],
        'u' => [0x00, 0x00, 0x11, 0x11, 0x11, 0x13, 0x0D],
        'v' => [0x00, 0x00, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'w' => [0x00, 0x00, 0x11, 0x11, 0x15, 0x15, 0x0A],
        'x' => [0x00, 0x00, 0x11, 0x0A, 0x04, 0x0A, 0x11],
        'y' => [0x00, 0x00, 0x11, 0x11, 0x0F, 0x01, 0x0E],
        'z' => [0x00, 0x00, 0x1F, 0x02, 0x04, 0x08, 0x1F],
        '_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F],
        '|' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        _ => [0x00, 0x0E, 0x01, 0x06, 0x04, 0x00, 0x04],
    }
}
