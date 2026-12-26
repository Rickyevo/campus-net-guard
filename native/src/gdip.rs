//! Zero-dependency Windows GDI+ wrapper for anti-aliased organic hand-drawn UI rendering.

use crate::ffi::HDC;
use std::ffi::c_void;
use std::ptr;

pub type GpGraphics = *mut c_void;
pub type GpBrush = *mut c_void;
pub type GpPen = *mut c_void;
pub type GpPath = *mut c_void;

pub const SMOOTHING_ANTI_ALIAS: i32 = 4;
pub const UNIT_PIXEL: i32 = 2;
pub const LINE_CAP_ROUND: i32 = 2;
pub const LINE_JOIN_ROUND: i32 = 2;
pub const DASH_CAP_ROUND: i32 = 2;
pub const DASH_STYLE_CUSTOM: i32 = 5;

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: usize,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const GdiplusStartupInput, output: *mut c_void) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipCreateFromHDC(hdc: HDC, graphics: *mut GpGraphics) -> i32;
    fn GdipDeleteGraphics(graphics: GpGraphics) -> i32;
    fn GdipSetSmoothingMode(graphics: GpGraphics, mode: i32) -> i32;
    fn GdipCreateSolidFill(color: u32, brush: *mut GpBrush) -> i32;
    fn GdipDeleteBrush(brush: GpBrush) -> i32;
    fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut GpPen) -> i32;
    fn GdipDeletePen(pen: GpPen) -> i32;
    fn GdipSetPenDashStyle(pen: GpPen, dash_style: i32) -> i32;
    fn GdipSetPenDashArray(pen: GpPen, dash: *const f32, count: i32) -> i32;
    fn GdipSetPenLineCap197819(pen: GpPen, start: i32, end: i32, dash_cap: i32) -> i32;
    fn GdipSetPenLineJoin(pen: GpPen, join: i32) -> i32;
    fn GdipCreatePath(fill_mode: i32, path: *mut GpPath) -> i32;
    fn GdipDeletePath(path: GpPath) -> i32;
    fn GdipAddPathBezier(
        path: GpPath,
        x1: f32, y1: f32, x2: f32, y2: f32,
        x3: f32, y3: f32, x4: f32, y4: f32,
    ) -> i32;
    fn GdipAddPathLine(path: GpPath, x1: f32, y1: f32, x2: f32, y2: f32) -> i32;
    fn GdipClosePathFigure(path: GpPath) -> i32;
    fn GdipDrawPath(graphics: GpGraphics, pen: GpPen, path: GpPath) -> i32;
    fn GdipFillPath(graphics: GpGraphics, brush: GpBrush, path: GpPath) -> i32;
    fn GdipDrawLine(graphics: GpGraphics, pen: GpPen, x1: f32, y1: f32, x2: f32, y2: f32) -> i32;
    fn GdipFillEllipse(graphics: GpGraphics, brush: GpBrush, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipFillRectangle(graphics: GpGraphics, brush: GpBrush, x: f32, y: f32, w: f32, h: f32) -> i32;
}

#[inline]
pub const fn argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

#[inline]
pub const fn hex_rgb(hex: u32) -> u32 {
    0xFF00_0000 | hex
}

/// Deterministic tiny noise in [-1.0, 1.0] for consistent organic pen wobble (zero flicker).
#[inline]
fn hash_noise(seed: u32, idx: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ idx.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    ((x & 0xFFFF) as f32 / 32767.5) - 1.0
}

pub struct GdipSession {
    token: usize,
}

impl GdipSession {
    pub fn start() -> Option<Self> {
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: 0,
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        let mut token = 0usize;
        let st = unsafe { GdiplusStartup(&mut token, &input, ptr::null_mut()) };
        if st == 0 {
            Some(Self { token })
        } else {
            None
        }
    }
}

impl Drop for GdipSession {
    fn drop(&mut self) {
        if self.token != 0 {
            unsafe { GdiplusShutdown(self.token) };
        }
    }
}

pub struct Canvas {
    g: GpGraphics,
}

impl Canvas {
    pub fn from_hdc(hdc: HDC) -> Option<Self> {
        let mut g: GpGraphics = ptr::null_mut();
        let st = unsafe { GdipCreateFromHDC(hdc, &mut g) };
        if st != 0 || g.is_null() {
            return None;
        }
        unsafe { GdipSetSmoothingMode(g, SMOOTHING_ANTI_ALIAS) };
        Some(Self { g })
    }

    pub fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        let mut b: GpBrush = ptr::null_mut();
        unsafe {
            if GdipCreateSolidFill(color, &mut b) == 0 {
                // Temporarily disable AA on solid fills so x=0 / y=0 never leaves a half-pixel seam
                GdipSetSmoothingMode(self.g, 0);
                GdipFillRectangle(self.g, b, x - 1.0, y - 1.0, w + 2.0, h + 2.0);
                GdipSetSmoothingMode(self.g, SMOOTHING_ANTI_ALIAS);
                GdipDeleteBrush(b);
            }
        }
    }

    pub fn fill_ellipse(&self, x: f32, y: f32, w: f32, h: f32, color: u32) {
        let mut b: GpBrush = ptr::null_mut();
        unsafe {
            if GdipCreateSolidFill(color, &mut b) == 0 {
                GdipFillEllipse(self.g, b, x, y, w, h);
                GdipDeleteBrush(b);
            }
        }
    }

    /// Build a smooth rounded rectangle path with gentle organic hand-drawn wobble.
    fn build_sketch_round_path(x: f32, y: f32, w: f32, h: f32, r_in: f32, wobble: f32, seed: u32) -> GpPath {
        let r = r_in.min(w * 0.48).min(h * 0.48).max(2.0);
        let k = 0.552_284_8 * r;
        let n = |i: u32| -> f32 { hash_noise(seed, i) * wobble };

        let x0 = x;
        let y0 = y;
        let x1 = x + w;
        let y1 = y + h;

        let mut path: GpPath = ptr::null_mut();
        unsafe {
            if GdipCreatePath(0, &mut path) != 0 {
                return ptr::null_mut();
            }
            // Top edge (left->right) with gentle bow
            let tx1 = x0 + r;
            let ty1 = y0 + n(1) * 0.45;
            let tx2 = x1 - r;
            let ty2 = y0 + n(2) * 0.45;
            GdipAddPathBezier(
                path,
                tx1, ty1,
                x0 + w * 0.35, y0 + n(3),
                x0 + w * 0.65, y0 + n(4),
                tx2, ty2,
            );
            // Top-right smooth rounded corner
            let ry1 = y0 + r;
            GdipAddPathBezier(
                path,
                tx2, ty2,
                tx2 + k, ty2 + n(5) * 0.2,
                x1 + n(6) * 0.2, ry1 - k,
                x1 + n(7) * 0.45, ry1,
            );
            // Right edge (top->bottom)
            let ry2 = y1 - r;
            GdipAddPathBezier(
                path,
                x1 + n(7) * 0.45, ry1,
                x1 + n(8), y0 + h * 0.35,
                x1 + n(9), y0 + h * 0.65,
                x1 + n(10) * 0.45, ry2,
            );
            // Bottom-right smooth rounded corner
            let bx2 = x1 - r;
            GdipAddPathBezier(
                path,
                x1 + n(10) * 0.45, ry2,
                x1 + n(11) * 0.2, ry2 + k,
                bx2 + k, y1 + n(12) * 0.2,
                bx2, y1 + n(13) * 0.45,
            );
            // Bottom edge (right->left)
            let bx1 = x0 + r;
            GdipAddPathBezier(
                path,
                bx2, y1 + n(13) * 0.45,
                x0 + w * 0.65, y1 + n(14),
                x0 + w * 0.35, y1 + n(15),
                bx1, y1 + n(16) * 0.45,
            );
            // Bottom-left smooth rounded corner
            let ly2 = y1 - r;
            GdipAddPathBezier(
                path,
                bx1, y1 + n(16) * 0.45,
                bx1 - k, y1 + n(17) * 0.2,
                x0 + n(18) * 0.2, ly2 + k,
                x0 + n(19) * 0.45, ly2,
            );
            // Left edge (bottom->top)
            let ly1 = y0 + r;
            GdipAddPathBezier(
                path,
                x0 + n(19) * 0.45, ly2,
                x0 + n(20), y0 + h * 0.65,
                x0 + n(21), y0 + h * 0.35,
                x0 + n(22) * 0.45, ly1,
            );
            // Top-left smooth rounded corner back to start
            GdipAddPathBezier(
                path,
                x0 + n(22) * 0.45, ly1,
                x0 + n(23) * 0.2, ly1 - k,
                tx1 - k, ty1 + n(24) * 0.2,
                tx1, ty1,
            );
            GdipClosePathFigure(path);
        }
        path
    }

    pub fn draw_sketch_box(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        fill_color: Option<u32>,
        stroke_color: Option<u32>,
        stroke_width: f32,
        wobble: f32,
        seed: u32,
    ) {
        let path = Self::build_sketch_round_path(x, y, w, h, radius, wobble, seed);
        if path.is_null() {
            return;
        }
        unsafe {
            if let Some(fc) = fill_color {
                let mut b: GpBrush = ptr::null_mut();
                if GdipCreateSolidFill(fc, &mut b) == 0 {
                    GdipFillPath(self.g, b, path);
                    GdipDeleteBrush(b);
                }
            }
            if let Some(sc) = stroke_color {
                let mut p: GpPen = ptr::null_mut();
                if GdipCreatePen1(sc, stroke_width, UNIT_PIXEL, &mut p) == 0 {
                    GdipSetPenLineCap197819(p, LINE_CAP_ROUND, LINE_CAP_ROUND, DASH_CAP_ROUND);
                    GdipSetPenLineJoin(p, LINE_JOIN_ROUND);
                    GdipDrawPath(self.g, p, path);
                    GdipDeletePen(p);
                }
            }
            GdipDeletePath(path);
        }
    }

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, color: u32, width: f32) {
        let mut p: GpPen = ptr::null_mut();
        unsafe {
            if GdipCreatePen1(color, width, UNIT_PIXEL, &mut p) == 0 {
                GdipSetPenLineCap197819(p, LINE_CAP_ROUND, LINE_CAP_ROUND, DASH_CAP_ROUND);
                GdipDrawLine(self.g, p, x1, y1, x2, y2);
                GdipDeletePen(p);
            }
        }
    }

    /// Soft hand-drawn dashed divider line (slight natural wave).
    pub fn draw_dashed_line(
        &self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: u32,
        width: f32,
        dash: f32,
        gap: f32,
    ) {
        let mut p: GpPen = ptr::null_mut();
        unsafe {
            if GdipCreatePen1(color, width, UNIT_PIXEL, &mut p) == 0 {
                GdipSetPenDashStyle(p, DASH_STYLE_CUSTOM);
                let arr = [dash, gap];
                GdipSetPenDashArray(p, arr.as_ptr(), 2);
                GdipSetPenLineCap197819(p, LINE_CAP_ROUND, LINE_CAP_ROUND, DASH_CAP_ROUND);
                GdipDrawLine(self.g, p, x1, y1, x2, y2);
                GdipDeletePen(p);
            }
        }
    }

    /// Organic translucent-feeling marker highlighter swipe with smooth rounded ends.
    pub fn draw_marker_swipe(&self, x: f32, y: f32, w: f32, h: f32, color: u32, seed: u32) {
        let n = |i: u32| hash_noise(seed, i);
        let skew = n(1) * 1.4;
        self.draw_sketch_box(
            x,
            y + skew * 0.4,
            w,
            h,
            h * 0.42,
            Some(color),
            None,
            0.0,
            0.9,
            seed.wrapping_add(77),
        );
    }

    /// Warm dot-grid notebook paper background.
    pub fn draw_dot_grid_paper(&self, w: i32, h: i32, step: i32, bg: u32, dot: u32, dot_sz: f32) {
        self.fill_rect(0.0, 0.0, w as f32, h as f32, bg);
        let mut b: GpBrush = ptr::null_mut();
        unsafe {
            if GdipCreateSolidFill(dot, &mut b) != 0 {
                return;
            }
            let half = dot_sz * 0.5;
            let mut y = step / 2;
            while y < h {
                let mut x = step / 2;
                while x < w {
                    GdipFillEllipse(self.g, b, x as f32 - half, y as f32 - half, dot_sz, dot_sz);
                    x += step;
                }
                y += step;
            }
            GdipDeleteBrush(b);
        }
    }

    /// Draw a smooth hand-drawn checkmark inside a rounded checkbox.
    pub fn draw_checkmark(&self, x: f32, y: f32, sz: f32, color: u32, width: f32) {
        let mut path: GpPath = ptr::null_mut();
        let mut p: GpPen = ptr::null_mut();
        unsafe {
            if GdipCreatePath(0, &mut path) != 0 {
                return;
            }
            GdipAddPathLine(path, x + sz * 0.22, y + sz * 0.53, x + sz * 0.42, y + sz * 0.74);
            GdipAddPathLine(path, x + sz * 0.42, y + sz * 0.74, x + sz * 0.80, y + sz * 0.26);
            if GdipCreatePen1(color, width, UNIT_PIXEL, &mut p) == 0 {
                GdipSetPenLineCap197819(p, LINE_CAP_ROUND, LINE_CAP_ROUND, DASH_CAP_ROUND);
                GdipSetPenLineJoin(p, LINE_JOIN_ROUND);
                GdipDrawPath(self.g, p, path);
                GdipDeletePen(p);
            }
            GdipDeletePath(path);
        }
    }

    /// Draw tiny rounded smooth Wi-Fi arc badge (brand mark in header).
    pub fn draw_brand_badge(&self, x: f32, y: f32, sz: f32, fill: u32, ink: u32) {
        self.draw_sketch_box(x, y, sz, sz, sz * 0.34, Some(fill), Some(ink), 1.5, 0.55, 901);
        let cx = x + sz * 0.5;
        let cy = y + sz * 0.68;
        let mut p: GpPen = ptr::null_mut();
        unsafe {
            if GdipCreatePen1(ink, 1.8, UNIT_PIXEL, &mut p) == 0 {
                GdipSetPenLineCap197819(p, LINE_CAP_ROUND, LINE_CAP_ROUND, DASH_CAP_ROUND);
                // Smooth outer & inner Wi-Fi waves using Bezier arcs
                for (span, lift) in [(sz * 0.31, sz * 0.34), (sz * 0.18, sz * 0.20)] {
                    let mut path: GpPath = ptr::null_mut();
                    if GdipCreatePath(0, &mut path) == 0 {
                        GdipAddPathBezier(
                            path,
                            cx - span, cy - lift * 0.45,
                            cx - span * 0.45, cy - lift,
                            cx + span * 0.45, cy - lift,
                            cx + span, cy - lift * 0.45,
                        );
                        GdipDrawPath(self.g, p, path);
                        GdipDeletePath(path);
                    }
                }
                GdipDeletePen(p);
            }
        }
        self.fill_ellipse(cx - 2.0, cy - 2.0, 4.0, 4.0, ink);
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        if !self.g.is_null() {
            unsafe { GdipDeleteGraphics(self.g) };
            self.g = ptr::null_mut();
        }
    }
}
