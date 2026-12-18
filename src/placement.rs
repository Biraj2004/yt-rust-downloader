use serde::{Deserialize, Serialize};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{
        GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO,
        MonitorFromPoint, MonitorFromRect, MonitorFromWindow,
    },
    UI::{
        HiDpi::GetDpiForWindow,
        WindowsAndMessaging::{
            GetClientRect, GetCursorPos, GetWindowRect, IsIconic, IsZoomed, SWP_NOACTIVATE,
            SWP_NOZORDER, SetWindowPos,
        },
    },
};

pub const DEFAULT_SIZE: [f32; 2] = [1008.0, 560.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub min: [f32; 2],
    pub max: [f32; 2],
}

fn work_area(monitor: HMONITOR) -> Option<RECT> {
    // MONITORINFO contains only numeric fields and RECTs, and requires its size before the call.
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<MONITORINFO>() as u32;
    (unsafe { GetMonitorInfoW(monitor, &mut info) } != 0).then_some(info.rcWork)
}

fn limits_for(work: RECT, frame: [i32; 2], scale: f32) -> Limits {
    let max = [
        ((work.right - work.left - frame[0]).max(1) as f32 / scale)
            .floor()
            .max(1.0),
        ((work.bottom - work.top - frame[1]).max(1) as f32 / scale)
            .floor()
            .max(1.0),
    ];
    Limits {
        min: [DEFAULT_SIZE[0].min(max[0]), DEFAULT_SIZE[1].min(max[1])],
        max,
    }
}

fn frame_metrics(window: HWND) -> Option<([i32; 2], f32)> {
    // On success Windows fills both RECTs in physical pixels.
    let mut outer: RECT = unsafe { std::mem::zeroed() };
    let mut client = outer;
    unsafe {
        if GetWindowRect(window, &mut outer) == 0 || GetClientRect(window, &mut client) == 0 {
            return None;
        }
        let frame = [
            (outer.right - outer.left - client.right).max(0),
            (outer.bottom - outer.top - client.bottom).max(0),
        ];
        let dpi = GetDpiForWindow(window);
        Some((frame, if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }))
    }
}

impl Limits {
    pub fn read(owner: isize) -> Option<Self> {
        let window = owner as HWND;
        if unsafe { IsIconic(window) != 0 || IsZoomed(window) != 0 } {
            return None;
        }
        let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
        let (frame, scale) = frame_metrics(window)?;
        Some(limits_for(work_area(monitor)?, frame, scale))
    }
}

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

    fn fit(self, work: RECT, center: bool, minimum: [i32; 2]) -> Self {
        let w = (work.right - work.left).max(1);
        let h = (work.bottom - work.top).max(1);
        let width = self.width.clamp(minimum[0].clamp(1, w), w);
        let height = self.height.clamp(minimum[1].clamp(1, h), h);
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
            let Some(rect) = saved.or_else(|| Self::read(owner)) else {
                return;
            };
            if let (Some(work), Some((frame, scale))) = (work_area(monitor), frame_metrics(window))
            {
                let limits = limits_for(work, frame, scale);
                let minimum = [
                    (limits.min[0] * scale).round() as i32 + frame[0],
                    (limits.min[1] * scale).round() as i32 + frame[1],
                ];
                let rect = rect.fit(work, center, minimum);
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
            saved.fit(work, true, [520, 380]),
            Placement {
                left: -1410,
                top: 260,
                ..saved
            }
        );
        assert_eq!(
            saved.fit(work, false, [520, 380]),
            Placement {
                left: -900,
                top: 40,
                ..saved
            }
        );
    }

    #[test]
    fn resize_limits_respect_dpi_and_small_work_areas() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let limits = limits_for(work, [16, 38], 1.25);
        assert_eq!(limits.min, DEFAULT_SIZE);
        assert_eq!(limits.max, [1523.0, 801.0]);
        let small = RECT {
            right: 1100,
            bottom: 680,
            ..work
        };
        let limits = limits_for(small, [16, 38], 1.25);
        assert_eq!(limits.min, limits.max);
        assert!(limits.min[0] < DEFAULT_SIZE[0]);
    }

    #[test]
    fn saved_window_cannot_shrink_below_default_but_can_expand_up_to_work_area() {
        let work = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        };
        let min = [1024, 598];
        let shrunk = Placement {
            left: 100,
            top: 100,
            width: 800,
            height: 450,
        }
        .fit(work, false, min);
        assert_eq!((shrunk.width, shrunk.height), (1024, 598));

        let expanded = Placement {
            left: 50,
            top: 40,
            width: 1400,
            height: 820,
        }
        .fit(work, false, min);
        assert_eq!((expanded.width, expanded.height), (1400, 820));

        let oversized = Placement {
            left: 0,
            top: 0,
            width: 2400,
            height: 1200,
        }
        .fit(work, false, min);
        assert_eq!((oversized.width, oversized.height), (1920, 1040));
    }
}
