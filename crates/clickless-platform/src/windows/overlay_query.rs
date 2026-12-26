//! Native F7 text preview only. No target metadata, input or desktop reads.
//! Draw white text onto a private black DIB as a grayscale coverage mask.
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

struct Selected<'a> {
    dc: &'a MemoryDc,
    object: HGDIOBJ,
    previous: HGDIOBJ,
}

impl<'a> Selected<'a> {
    fn new(dc: &'a MemoryDc, object: HGDIOBJ) -> Option<Self> {
        if object.is_null() {
            return None;
        }
        let previous = unsafe { SelectObject(dc.0, object) };
        if previous.is_null() || previous as usize == usize::MAX {
            unsafe { DeleteObject(object) };
            return None;
        }
        Some(Self {
            dc,
            object,
            previous,
        })
    }
}

impl Drop for Selected<'_> {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc.0, self.previous);
            DeleteObject(self.object);
        }
    }
}

pub(super) fn coverage(preview: &NativeQuery) -> Option<Vec<u8>> {
    let rect = preview.rect();
    let width = i32::try_from(rect.width).ok()?;
    let height = i32::try_from(rect.height).ok()?;
    let units: Vec<u16> = preview.text().encode_utf16().take(26).collect();
    if !(1..=768).contains(&width)
        || !(1..=36).contains(&height)
        || !(2..=25).contains(&units.len())
    {
        return None;
    }
    let length = usize::try_from(width * height * 4).ok()?;
    let memory = unsafe { CreateCompatibleDC(null_mut()) };
    if memory.is_null() {
        return None;
    }
    let dc = MemoryDc(memory);
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = size_of_val(&info.bmiHeader) as u32;
    info.bmiHeader.biWidth = width;
    info.bmiHeader.biHeight = -height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB;
    let mut bits = null_mut();
    let bitmap = unsafe { CreateDIBSection(dc.0, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
    let _bitmap = Selected::new(&dc, bitmap)?;
    if bits.is_null() {
        return None;
    }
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
    let _font = Selected::new(&dc, font)?;
    let mut glyphs = [0u16; 25];
    let mut size = SIZE::default();
    let count = units.len() as i32;
    if unsafe {
        GetGlyphIndicesW(
            dc.0,
            units.as_ptr(),
            count,
            glyphs.as_mut_ptr(),
            GGI_MARK_NONEXISTING_GLYPHS,
        )
    } != units.len() as u32
        || glyphs[..units.len()]
            .iter()
            .any(|&glyph| glyph == 0 || glyph == u16::MAX)
        || unsafe { GetTextExtentPoint32W(dc.0, units.as_ptr(), count, &mut size) } == 0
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
        std::ptr::write_bytes(bits.cast::<u8>(), 0, length);
        if SetTextColor(dc.0, 0x00ff_ffff) == u32::MAX || SetBkMode(dc.0, TRANSPARENT as i32) == 0 {
            return None;
        }
        let drawn = ExtTextOutW(
            dc.0,
            (width - size.cx) / 2,
            (height - size.cy) / 2,
            ETO_CLIPPED,
            &box_rect,
            units.as_ptr(),
            units.len() as u32,
            null(),
        );
        // A selected DIB must be synchronized before CPU access even if
        // drawing failed or was only partially completed.
        if GdiFlush() == 0 || drawn == 0 {
            return None;
        }
        Some(std::slice::from_raw_parts(bits.cast::<u8>(), length).to_vec())
    }
}
