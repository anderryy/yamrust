use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const ICON_RGBA_64: &[u8] = include_bytes!("../assets/icon_64.rgba");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    TogglePlay,
    Next,
    ToggleLike,
    ShowOrRestore,
    Quit,
}

pub struct TrayController {
    tray: TrayIcon,
    toggle_item: MenuItem,
    like_item: MenuItem,
}

impl TrayController {
    pub fn init<F>(on_action: F) -> Option<Self>
    where
        F: Fn(TrayAction) + Send + Sync + 'static,
    {
        let icon = match Icon::from_rgba(ICON_RGBA_64.to_vec(), 64, 64) {
            Ok(i) => i,
            Err(err) => {
                eprintln!("[tray] icon load failed: {err}");
                return None;
            }
        };

        let menu = Menu::new();
        let toggle_item = MenuItem::with_id("tray_toggle", "Воспроизвести", true, None);
        let next_item = MenuItem::with_id("tray_next", "Следующий трек", true, None);
        let like_item = MenuItem::with_id("tray_like", "Мне нравится", true, None);
        let show_item = MenuItem::with_id("tray_show", "Показать YamRust", true, None);
        let quit_item = MenuItem::with_id("tray_quit", "Выйти", true, None);

        let _ = menu.append(&toggle_item);
        let _ = menu.append(&next_item);
        let _ = menu.append(&like_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&show_item);
        let _ = menu.append(&quit_item);

        let tray = match TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("YamRust")
            .with_icon(icon)
            .build()
        {
            Ok(t) => t,
            Err(err) => {
                eprintln!("[tray] build failed: {err}");
                return None;
            }
        };

        let on_menu = std::sync::Arc::new(on_action);
        let on_icon = on_menu.clone();

        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let action = match event.id().0.as_str() {
                "tray_toggle" => Some(TrayAction::TogglePlay),
                "tray_next" => Some(TrayAction::Next),
                "tray_like" => Some(TrayAction::ToggleLike),
                "tray_show" => Some(TrayAction::ShowOrRestore),
                "tray_quit" => Some(TrayAction::Quit),
                _ => None,
            };
            if let Some(action) = action {
                on_menu(action);
            }
        }));

        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => on_icon(TrayAction::ShowOrRestore),
            _ => {}
        }));

        Some(Self {
            tray,
            toggle_item,
            like_item,
        })
    }

    pub fn update_state(
        &self,
        title: Option<&str>,
        artist: Option<&str>,
        is_playing: bool,
        is_liked: bool,
    ) {
        self.toggle_item.set_text(if is_playing {
            "Пауза"
        } else {
            "Воспроизвести"
        });
        self.like_item.set_text(if is_liked {
            "Убрать лайк"
        } else {
            "Мне нравится"
        });

        let tooltip = match (title, artist) {
            (Some(t), Some(a)) if !t.trim().is_empty() => format!("{t} — {a} | YamRust"),
            (Some(t), _) if !t.trim().is_empty() => format!("{t} | YamRust"),
            _ => "YamRust".to_string(),
        };
        let _ = self.tray.set_tooltip(Some(tooltip));
    }
}
