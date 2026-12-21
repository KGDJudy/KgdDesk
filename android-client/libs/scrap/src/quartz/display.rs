use std::mem;

use super::ffi::*;

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
#[repr(C)]
pub struct Display(u32);

impl Display {
    pub fn primary() -> Display {
        Display(unsafe { CGMainDisplayID() })
    }

    pub fn online() -> Result<Vec<Display>, CGError> {
        unsafe {
            #[allow(invalid_value)]
            let mut arr: [u32; 16] = mem::MaybeUninit::uninit().assume_init();
            let mut len: u32 = 0;

            match CGGetOnlineDisplayList(16, arr.as_mut_ptr(), &mut len) {
                CGError::Success => (),
                x => return Err(x),
            }

            let mut res = Vec::with_capacity(16);
            for i in 0..len as usize {
                res.push(Display(*arr.get_unchecked(i)));
            }
            Ok(res)
        }
    }

    pub fn id(self) -> u32 {
        self.0
    }

    pub fn width(self) -> usize {
        let w = unsafe { CGDisplayPixelsWide(self.0) };
        let s = self.scale();
        if s > 1.0 {
            ((w as f64) * s).round() as usize
        } else {
            w
        }
    }

    pub fn height(self) -> usize {
        let h = unsafe { CGDisplayPixelsHigh(self.0) };
        let s = self.scale();
        if s > 1.0 {
            ((h as f64) * s).round() as usize
        } else {
            h
        }
    }

    pub fn is_builtin(self) -> bool {
        unsafe { CGDisplayIsBuiltin(self.0) != 0 }
    }

    pub fn is_primary(self) -> bool {
        unsafe { CGDisplayIsMain(self.0) != 0 }
    }

    pub fn is_active(self) -> bool {
        unsafe { CGDisplayIsActive(self.0) != 0 }
    }

    pub fn is_online(self) -> bool {
        unsafe { CGDisplayIsOnline(self.0) != 0 }
    }

    pub fn scale(self) -> f64 {
        let s = unsafe { BackingScaleFactor(self.0) as _ };
        if s > 1. {
            let enable_retina = super::ENABLE_RETINA.lock().unwrap().clone();
            if enable_retina && self.retina_capture_fits(s) {
                return s;
            }
        }
        1.
    }

    /// KgdDesk: 按 Retina 像素采集后的尺寸是否还在硬件编码能力内。
    ///
    /// 6K 屏（6016x3384）超出 Intel Mac 的 VideoToolbox 硬件编码上限，
    /// 强采只会掉进软件编码（实测 6.7fps），所以这里退回逻辑分辨率。
    fn retina_capture_fits(self, scale: f64) -> bool {
        let (max_w, max_h) = match super::MAX_CAPTURE_SIZE.lock() {
            Ok(max) => *max,
            Err(_) => return true,
        };
        let w = unsafe { CGDisplayPixelsWide(self.0) };
        let h = unsafe { CGDisplayPixelsHigh(self.0) };
        let w = ((w as f64) * scale).round() as usize;
        let h = ((h as f64) * scale).round() as usize;
        let fits = capture_fits_limit(w, h, max_w, max_h);
        if !fits {
            crate::log_retina_clamped_once(w, h, max_w, max_h);
        }
        fits
    }

    pub fn bounds(self) -> CGRect {
        unsafe { CGDisplayBounds(self.0) }
    }
}

/// KgdDesk: 采集尺寸是否在给定上限内（`0` 表示该维度不限制）。
pub(crate) fn capture_fits_limit(w: usize, h: usize, max_w: usize, max_h: usize) -> bool {
    if max_w == 0 || max_h == 0 {
        return true;
    }
    w <= max_w && h <= max_h
}

#[cfg(test)]
mod capture_limit_tests {
    use super::capture_fits_limit;

    /// 6K 面板（6016x3384）必须被挡下来：本机实测这个尺寸 HEVC 硬编只有 6.7fps，
    /// 退回逻辑分辨率（3008x1692）后是 76fps。
    #[test]
    fn six_k_retina_is_rejected() {
        assert!(!capture_fits_limit(6016, 3384, 4096, 2304));
    }

    #[test]
    fn logical_resolution_of_six_k_is_accepted() {
        assert!(capture_fits_limit(3008, 1692, 4096, 2304));
    }

    #[test]
    fn four_k_is_still_accepted() {
        assert!(capture_fits_limit(3840, 2160, 4096, 2304));
    }

    #[test]
    fn zero_limit_means_no_limit() {
        assert!(capture_fits_limit(6016, 3384, 0, 0));
    }
}
