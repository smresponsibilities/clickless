//! Native F7 text preview only. No target metadata, input or desktop reads.
//! Draw white text onto a private black DIB as a grayscale coverage mask.
//! The opt-in runtime owns and warms one bounded raster before its keyboard hook starts.
use clickless_core::hints::presentation::NativeQuery;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DeleteDC, DeleteObject, ETO_CLIPPED,
    ExtTextOutW, FW_NORMAL, GGI_MARK_NONEXISTING_GLYPHS, GdiFlush, GetGlyphIndicesW,
    GetTextExtentPoint32W, HDC, HGDIOBJ, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};

struct MemoryDc(HDC);

impl Drop for MemoryDc {
    fn drop(&mut self) {
        unsafe { DeleteDC(self.0) };
    }
}

const WIDTH: i32 = 768;
const HEIGHT: i32 = 36;
const STRIDE: usize = WIDTH as usize * 4;
const BYTES: usize = STRIDE * HEIGHT as usize;

struct Selected {
    dc: HDC,
    object: HGDIOBJ,
    previous: HGDIOBJ,
}

impl Selected {
    fn new(dc: &MemoryDc, object: HGDIOBJ) -> Option<Self> {
        if object.is_null() {
            return None;
        }
        let previous = unsafe { SelectObject(dc.0, object) };
        if previous.is_null() || previous as usize == usize::MAX {
            unsafe { DeleteObject(object) };
            return None;
        }
        Some(Self {
            dc: dc.0,
            object,
            previous,
        })
    }
}

impl Drop for Selected {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.object);
        }
    }
}

pub(super) struct QueryRaster {
    // Drop order matters: unselect/delete both objects before the DC.
    _bitmap: Selected,
    _font: Selected,
    dc: MemoryDc,
    bits: std::ptr::NonNull<u8>,
}

impl QueryRaster {
    pub(super) fn prepare() -> Option<Self> {
        let memory = unsafe { CreateCompatibleDC(null_mut()) };
        if memory.is_null() {
            return None;
        }
        let dc = MemoryDc(memory);
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of_val(&info.bmiHeader) as u32;
        info.bmiHeader.biWidth = WIDTH;
        info.bmiHeader.biHeight = -HEIGHT;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        let mut bits = null_mut();
        let bitmap =
            unsafe { CreateDIBSection(dc.0, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
        let bitmap = Selected::new(&dc, bitmap)?;
        let bits = std::ptr::NonNull::new(bits.cast())?;
        let char_font: Vec<_> = "Segoe UI".encode_utf16().chain([0]).collect();
        let font = unsafe {
            CreateFontW(
                -19,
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
                DEFAULT_PITCH as u32,
                char_font.as_ptr(),
            )
        };
        let font = Selected::new(&dc, font)?;
        if unsafe { SetTextColor(dc.0, 0x00ff_ffff) } == u32::MAX
            || unsafe { SetBkMode(dc.0, TRANSPARENT as i32) } == 0
        {
            return None;
        }
        let mut raster = Self {
            _bitmap: bitmap,
            _font: font,
            dc,
            bits,
        };
        // Exercise the actual font mapper and raster path before accepting
        // any key. This fixed sample is local; no target or query is read.
        raster.render(320, HEIGHT, &[b'A' as u16, b'|' as u16])?;
        // Prime non-Latin glyph mapping where it is available, without
        // making missing glyphs a startup failure (the escaped UI remains).
        let _ = raster.render(320, HEIGHT, &[0x0442, b'|' as u16]);
        Some(raster)
    }

    pub(super) fn coverage(&mut self, preview: &NativeQuery) -> Option<Vec<u8>> {
        let rect = preview.rect();
        let width = i32::try_from(rect.width).ok()?;
        let height = i32::try_from(rect.height).ok()?;
        let mut units = [0u16; 26];
        let mut length = 0;
        for unit in preview.text().encode_utf16() {
            *units.get_mut(length)? = unit;
            length += 1;
        }
        self.render(width, height, &units[..length])
    }

    fn render(&mut self, width: i32, height: i32, units: &[u16]) -> Option<Vec<u8>> {
        if !(1..=WIDTH).contains(&width)
            || !(1..=HEIGHT).contains(&height)
            || !(2..=25).contains(&units.len())
        {
            return None;
        }
        let mut glyphs = [0u16; 25];
        let mut size = SIZE::default();
        let count = units.len() as i32;
        if unsafe {
            GetGlyphIndicesW(
                self.dc.0,
                units.as_ptr(),
                count,
                glyphs.as_mut_ptr(),
                GGI_MARK_NONEXISTING_GLYPHS,
            )
        } != units.len() as u32
            || glyphs[..units.len()]
                .iter()
                .any(|&glyph| glyph == 0 || glyph == u16::MAX)
            || unsafe { GetTextExtentPoint32W(self.dc.0, units.as_ptr(), count, &mut size) } == 0
            || !(1..=width - 12).contains(&size.cx)
            || !(1..=height - 4).contains(&size.cy)
        {
            return None;
        }
        let box_rect = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        unsafe {
            // The long-lived DIB is private and starts each frame blank.
            // GdiFlush synchronizes CPU access with the selected bitmap.
            if GdiFlush() == 0 {
                return None;
            }
            std::ptr::write_bytes(self.bits.as_ptr(), 0, BYTES);
            let drawn = ExtTextOutW(
                self.dc.0,
                (width - size.cx) / 2,
                (height - size.cy) / 2,
                ETO_CLIPPED,
                &box_rect,
                units.as_ptr(),
                units.len() as u32,
                null(),
            );
            let flushed = GdiFlush() != 0;
            let mask = if flushed && drawn != 0 {
                let bits = std::slice::from_raw_parts(self.bits.as_ptr(), BYTES);
                let row_bytes = width as usize * 4;
                let mut mask = Vec::with_capacity(row_bytes * height as usize);
                for row in bits.as_chunks::<STRIDE>().0.iter().take(height as usize) {
                    mask.extend_from_slice(&row[..row_bytes]);
                }
                Some(mask)
            } else {
                None
            };
            // Do not retain the previous typed query in the reusable DIB.
            // GdiFlush has drained the batch even when it returned an error.
            std::ptr::write_bytes(self.bits.as_ptr(), 0, BYTES);
            mask
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warmed_raster_packs_the_requested_crop_and_clears_native_storage() {
        let mut raster = QueryRaster::prepare().expect("system Segoe UI raster");
        for (width, height) in [(320, 30), (768, 36), (334, 36)] {
            let mask = raster
                .render(width, height, &[0x0442, b'|' as u16])
                .unwrap();
            assert_eq!(mask.len(), (width * height * 4) as usize);
            assert!(mask.iter().any(|&channel| channel != 0));
            let scratch = unsafe { std::slice::from_raw_parts(raster.bits.as_ptr(), BYTES) };
            assert!(scratch.iter().all(|&channel| channel == 0));
        }
        assert!(raster.render(WIDTH + 1, HEIGHT, &[65, 124]).is_none());
        assert!(raster.render(WIDTH, HEIGHT, &[65; 26]).is_none());
    }
}
