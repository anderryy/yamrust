use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskbarAction {
    Prev,
    TogglePlay,
    Next,
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        DefSubclassProc, ITaskbarList3, SetWindowSubclass, TaskbarList, THBF_ENABLED, THBN_CLICKED,
        THUMBBUTTON, THUMBBUTTONMASK, THB_FLAGS, THB_ICON, THB_TOOLTIP,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIcon, DestroyIcon, RegisterWindowMessageW, HICON, WM_COMMAND,
    };

    const ID_PREV: u32 = 1001;
    const ID_PLAY: u32 = 1002;
    const ID_NEXT: u32 = 1003;
    const SUBCLASS_ID: usize = 0x5941_4D52;

    #[derive(Clone, Copy)]
    enum GlyphKind {
        Prev,
        Play,
        Pause,
        Next,
    }

    pub struct TaskbarController {
        hwnd: HWND,
        taskbar: ITaskbarList3,
        icon_prev: HICON,
        icon_play: HICON,
        icon_pause: HICON,
        icon_next: HICON,
        added: Arc<AtomicBool>,
        is_playing: bool,
        _ctx: Box<SubclassCtx>,
    }

    struct SubclassCtx {
        taskbar: ITaskbarList3,
        taskbar_created_msg: u32,
        icon_prev: HICON,
        icon_play: HICON,
        icon_next: HICON,
        added: Arc<AtomicBool>,
        on_action: Box<dyn Fn(TaskbarAction) + Send + Sync>,
    }

    fn copy_tip(text: &str) -> [u16; 260] {
        let mut buf = [0u16; 260];
        for (i, ch) in text.encode_utf16().take(buf.len() - 1).enumerate() {
            buf[i] = ch;
        }
        buf
    }

    fn make_buttons(
        icon_prev: HICON,
        icon_mid: HICON,
        mid_tip: &str,
        icon_next: HICON,
    ) -> [THUMBBUTTON; 3] {
        let mask = THUMBBUTTONMASK(THB_ICON.0 | THB_TOOLTIP.0 | THB_FLAGS.0);
        [
            THUMBBUTTON {
                dwMask: mask,
                iId: ID_PREV,
                iBitmap: 0,
                hIcon: icon_prev,
                szTip: copy_tip("Предыдущий трек"),
                dwFlags: THBF_ENABLED,
            },
            THUMBBUTTON {
                dwMask: mask,
                iId: ID_PLAY,
                iBitmap: 0,
                hIcon: icon_mid,
                szTip: copy_tip(mid_tip),
                dwFlags: THBF_ENABLED,
            },
            THUMBBUTTON {
                dwMask: mask,
                iId: ID_NEXT,
                iBitmap: 0,
                hIcon: icon_next,
                szTip: copy_tip("Следующий трек"),
                dwFlags: THBF_ENABLED,
            },
        ]
    }

    fn sample_alpha(kind: GlyphKind, x: f32, y: f32) -> f32 {
        match kind {
            GlyphKind::Play => {
                // Smooth symmetric right triangle centered cleanly inside 24x24
                let dy = (y - 11.5).abs();
                if x < 6.5 || x > 18.5 {
                    return 0.0;
                }
                let t = (x - 6.5) / 12.0;
                let half_h = (1.0 - t) * 7.2;
                (half_h + 0.6 - dy).clamp(0.0, 1.0)
            }
            GlyphKind::Pause => {
                let in_y = y >= 5.0 && y <= 18.0;
                if !in_y {
                    return 0.0;
                }
                let left = (x >= 6.5 && x <= 10.0) as u8 as f32;
                let right = (x >= 13.5 && x <= 17.0) as u8 as f32;
                left.max(right)
            }
            GlyphKind::Prev => {
                let bar: f32 = if x >= 5.0 && x <= 7.5 && y >= 5.5 && y <= 17.5 {
                    1.0
                } else {
                    0.0
                };
                let dy = (y - 11.5).abs();
                let tri: f32 = if x >= 8.5 && x <= 18.0 {
                    let t = (18.0 - x) / 9.5;
                    let half_h = (1.0 - t) * 6.2;
                    (half_h + 0.6 - dy).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                bar.max(tri)
            }
            GlyphKind::Next => {
                let bar: f32 = if x >= 16.0 && x <= 18.5 && y >= 5.5 && y <= 17.5 {
                    1.0
                } else {
                    0.0
                };
                let dy = (y - 11.5).abs();
                let tri: f32 = if x >= 5.5 && x <= 15.0 {
                    let t = (x - 5.5) / 9.5;
                    let half_h = (1.0 - t) * 6.2;
                    (half_h + 0.6 - dy).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                bar.max(tri)
            }
        }
    }

    fn build_glyph_icon(kind: GlyphKind) -> HICON {
        const W: usize = 24;
        const H: usize = 24;
        let mut xor_bgra = vec![0u8; W * H * 4];
        let and_mask = vec![0u8; (W / 8) * H];

        for py in 0..H {
            for px in 0..W {
                // 2x2 supersampling for crisp anti-aliased white icons on dark taskbar preview
                let mut acc = 0.0f32;
                for sy in [0.25, 0.75] {
                    for sx in [0.25, 0.75] {
                        acc += sample_alpha(kind, px as f32 + sx, py as f32 + sy);
                    }
                }
                let a = (acc * 0.25).clamp(0.0, 1.0);
                let byte_a = (a * 255.0).round() as u8;
                let premul = (a * 246.0).round() as u8;
                let idx = (py * W + px) * 4;
                xor_bgra[idx] = premul;
                xor_bgra[idx + 1] = premul;
                xor_bgra[idx + 2] = premul;
                xor_bgra[idx + 3] = byte_a;
            }
        }

        unsafe {
            CreateIcon(
                None,
                W as i32,
                H as i32,
                1,
                32,
                and_mask.as_ptr(),
                xor_bgra.as_ptr(),
            )
            .unwrap_or_default()
        }
    }

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _uid: usize,
        ref_data: usize,
    ) -> LRESULT {
        let ctx = &*(ref_data as *const SubclassCtx);
        if ctx.taskbar_created_msg != 0 && msg == ctx.taskbar_created_msg {
            let btns = make_buttons(ctx.icon_prev, ctx.icon_play, "Воспроизвести", ctx.icon_next);
            if !ctx.added.swap(true, Ordering::AcqRel) {
                let _ = ctx.taskbar.ThumbBarAddButtons(hwnd, &btns);
            } else {
                let _ = ctx.taskbar.ThumbBarUpdateButtons(hwnd, &btns);
            }
        } else if msg == WM_COMMAND {
            let notify = ((wparam.0 >> 16) & 0xffff) as u32;
            let btn_id = (wparam.0 & 0xffff) as u32;
            if notify == THBN_CLICKED {
                match btn_id {
                    ID_PREV => (ctx.on_action)(TaskbarAction::Prev),
                    ID_PLAY => (ctx.on_action)(TaskbarAction::TogglePlay),
                    ID_NEXT => (ctx.on_action)(TaskbarAction::Next),
                    _ => {}
                }
                return LRESULT(0);
            }
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }

    impl TaskbarController {
        pub fn init<F>(hwnd_raw: isize, on_action: F) -> Option<Self>
        where
            F: Fn(TaskbarAction) + Send + Sync + 'static,
        {
            if hwnd_raw == 0 {
                return None;
            }
            let hwnd = HWND(hwnd_raw);
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let Ok(taskbar): windows::core::Result<ITaskbarList3> =
                    CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)
                else {
                    return None;
                };
                if taskbar.HrInit().is_err() {
                    return None;
                }

                let icon_prev = build_glyph_icon(GlyphKind::Prev);
                let icon_play = build_glyph_icon(GlyphKind::Play);
                let icon_pause = build_glyph_icon(GlyphKind::Pause);
                let icon_next = build_glyph_icon(GlyphKind::Next);

                let added = Arc::new(AtomicBool::new(false));
                let taskbar_created_msg = RegisterWindowMessageW(w!("TaskbarButtonCreated"));

                // Attempt immediate registration in case TaskbarButtonCreated already fired before init.
                let btns = make_buttons(icon_prev, icon_play, "Воспроизвести", icon_next);
                if taskbar.ThumbBarAddButtons(hwnd, &btns).is_ok() {
                    added.store(true, Ordering::Release);
                }

                let ctx = Box::new(SubclassCtx {
                    taskbar: taskbar.clone(),
                    taskbar_created_msg,
                    icon_prev,
                    icon_play,
                    icon_next,
                    added: Arc::clone(&added),
                    on_action: Box::new(on_action),
                });
                let ctx_ptr = &*ctx as *const SubclassCtx as usize;
                let _ = SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, ctx_ptr);

                let _ = &PCWSTR::null();
                Some(Self {
                    hwnd,
                    taskbar,
                    icon_prev,
                    icon_play,
                    icon_pause,
                    icon_next,
                    added,
                    is_playing: false,
                    _ctx: ctx,
                })
            }
        }

        pub fn set_playing(&mut self, playing: bool) {
            if self.is_playing == playing {
                return;
            }
            self.is_playing = playing;
            let (icon_mid, tip) = if playing {
                (self.icon_pause, "Пауза")
            } else {
                (self.icon_play, "Воспроизвести")
            };
            let btns = make_buttons(self.icon_prev, icon_mid, tip, self.icon_next);
            unsafe {
                if !self.added.load(Ordering::Acquire) {
                    if self.taskbar.ThumbBarAddButtons(self.hwnd, &btns).is_ok() {
                        self.added.store(true, Ordering::Release);
                    }
                } else {
                    let _ = self.taskbar.ThumbBarUpdateButtons(self.hwnd, &btns);
                }
            }
        }
    }

    impl Drop for TaskbarController {
        fn drop(&mut self) {
            unsafe {
                let _ = DestroyIcon(self.icon_prev);
                let _ = DestroyIcon(self.icon_play);
                let _ = DestroyIcon(self.icon_pause);
                let _ = DestroyIcon(self.icon_next);
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::*;
    pub struct TaskbarController;
    impl TaskbarController {
        pub fn init<F>(_hwnd: isize, _on_action: F) -> Option<Self>
        where
            F: Fn(TaskbarAction) + Send + Sync + 'static,
        {
            None
        }
        pub fn set_playing(&mut self, _playing: bool) {}
    }
}

pub use imp::TaskbarController;
