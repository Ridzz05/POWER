//! The words under the hologram, drawn with GDI.

use std::ptr::null_mut;

use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};

use crate::system::wide;

/// A picture GDI can draw on, top row first.
pub unsafe fn picture(width: i32, height: i32) -> Option<(HDC, *mut u8)> {
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = width;
        info.bmiHeader.biHeight = -height;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let dc = CreateCompatibleDC(null_mut());
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() {
            return None;
        }
        SelectObject(dc, bitmap);
        Some((dc, bits as *mut u8))
    }
}

unsafe fn fonts(scale: f32) -> [HFONT; 3] {
    // Bahnschrift has no Chinese characters.
    let face = wide(if crate::lang::chinese_enabled() { "Microsoft YaHei" } else { "Bahnschrift" });
    [12.0, 14.0, 18.0].map(|size| unsafe {
        CreateFontW(
            -(size * scale) as i32,
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            face.as_ptr(),
        )
    })
}

/// The captions: white on black, read back as how much light each pixel gets.
pub struct Text {
    dc: HDC,
    bits: *mut u8,
    fonts: [HFONT; 3],
    scale: f32,
    /// The picture is this wide; the words are laid out within `width` of it.
    pub stride: i32,
    pub width: i32,
    pub height: i32,
    /// Where the status and the owner's words end.
    bands: [i32; 2],
    /// Where the last line ends.
    pub end: i32,
    drawn: [String; 3],
}

impl Text {
    pub unsafe fn new(width: i32, height: i32) -> Option<Self> {
        unsafe {
            let (dc, bits) = picture(width, height)?;
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0x00FF_FFFF);
            Some(Self {
                dc,
                bits,
                fonts: fonts(1.0),
                scale: 0.0,
                stride: width,
                width,
                height,
                bands: [0; 2],
                end: 0,
                drawn: Default::default(),
            })
        }
    }

    /// Lay the words out again for another size.
    pub unsafe fn fit(&mut self, width: i32, scale: f32) {
        let width = width.min(self.stride);
        if (width, scale) == (self.width, self.scale) {
            return;
        }
        unsafe {
            // A font that is selected cannot be deleted, so put a stock one in its place.
            SelectObject(self.dc, GetStockObject(SYSTEM_FONT));
            for font in self.fonts {
                DeleteObject(font);
            }
            self.fonts = fonts(scale);
        }
        (self.width, self.scale, self.drawn) = (width, scale, Default::default());
    }

    /// Status, the owner's words, Power's words, from top to bottom.
    pub unsafe fn update(&mut self, lines: [String; 3]) {
        if self.drawn == lines {
            return;
        }
        unsafe {
            std::ptr::write_bytes(self.bits, 0, (self.stride * self.height * 4) as usize);
            let mut top = 0;
            let mut bottoms = [0; 3];
            // The most each part may take, so that a long answer cannot push the rest out.
            for (i, ((line, font), most)) in lines.iter().zip(self.fonts).zip([18.0, 38.0, 114.0]).enumerate() {
                bottoms[i] = top;
                if line.is_empty() {
                    continue;
                }
                SelectObject(self.dc, font);
                let text = wide(line);
                let style = DT_CENTER | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL | DT_END_ELLIPSIS;
                let bottom = (top + (most * self.scale) as i32).min(self.height);
                let mut area = RECT { left: 0, top, right: self.width, bottom };
                DrawTextW(self.dc, text.as_ptr(), -1, &mut area, style);
                let mut used = RECT { left: 0, top, right: self.width, bottom };
                DrawTextW(self.dc, text.as_ptr(), -1, &mut used, style | DT_CALCRECT);
                top = used.bottom.min(bottom) + (5.0 * self.scale) as i32;
                bottoms[i] = top;
            }
            self.end = top;
            self.bands = [bottoms[0], bottoms[1]];
            GdiFlush();
        }
        self.drawn = lines;
    }

    /// Which part a row of the picture belongs to: 0 the status, 1 the owner's words, 2 Power's.
    pub fn part(&self, row: i32) -> usize {
        self.bands.iter().filter(|end| row >= **end).count()
    }

    pub fn coverage(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.bits, (self.stride * self.height * 4) as usize) }
    }
}
