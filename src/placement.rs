use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO,
        MonitorFromPoint, MonitorFromRect,
    },
    UI::WindowsAndMessaging::{
        GetCursorPos, GetWindowRect, IsIconic, IsZoomed, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
    },
};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Placement {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Placement {
    fn bounds(self) -> RECT {
        RECT {
            left: self.left,
            top: self.top,
            right: self.left.saturating_add(self.width),
            bottom: self.top.saturating_add(self.height),
        }
    }

    fn fit(self, work: RECT, center: bool) -> Self {
        let w = (work.right - work.left).max(1);
        let h = (work.bottom - work.top).max(1);
        let width = self.width.clamp(520.min(w), w);
        let height = self.height.clamp(380.min(h), h);
        let (left, top) = if center {
            (work.left + (w - width) / 2, work.top + (h - height) / 2)
        } else {
            (
                self.left.clamp(work.left, work.right - width),
                self.top.clamp(work.top, work.bottom - height),
            )
        };
        Self {
            left,
            top,
            width,
            height,
        }
    }

    pub fn read(owner: isize) -> Option<Self> {
        let window = owner as HWND;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // Only normal geometry is persisted. Maximizing retains the previous restore size.
        unsafe {
            (IsIconic(window) == 0
                && IsZoomed(window) == 0
                && GetWindowRect(window, &mut rect) != 0)
                .then_some(Self {
                    left: rect.left,
                    top: rect.top,
                    width: rect.right - rect.left,
                    height: rect.bottom - rect.top,
                })
        }
    }

    pub fn apply(owner: isize, saved: Option<Self>) {
        let window = owner as HWND;
        // Win32 work areas and outer window bounds use the same physical-screen coordinates.
        unsafe {
            let mut monitor = saved.map_or(std::ptr::null_mut(), |rect| {
                MonitorFromRect(&rect.bounds(), MONITOR_DEFAULTTONULL)
            });
            let center = monitor.is_null();
            if center {
                let mut cursor = POINT { x: 0, y: 0 };
                GetCursorPos(&mut cursor);
                monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
            }
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            let Some(rect) = saved.or_else(|| Self::read(owner)) else {
                return;
            };
            if GetMonitorInfoW(monitor, &mut info) != 0 {
                let rect = rect.fit(info.rcWork, center);
                SetWindowPos(
                    window,
                    std::ptr::null_mut(),
                    rect.left,
                    rect.top,
                    rect.width,
                    rect.height,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remount_centers_on_work_area_and_restore_clamps_to_screen() {
        let work = RECT {
            left: -1920,
            top: 40,
            right: 0,
            bottom: 1080,
        };
        let saved = Placement {
            left: 200,
            top: -200,
            width: 900,
            height: 600,
        };
        assert_eq!(
            saved.fit(work, true),
            Placement {
                left: -1410,
                top: 260,
                ..saved
            }
        );
        assert_eq!(
            saved.fit(work, false),
            Placement {
                left: -900,
                top: 40,
                ..saved
            }
        );
    }
}
