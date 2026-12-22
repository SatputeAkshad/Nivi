//! Nivi's icon by the clock: a click opens the island, a right-click the menu.

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/// Menu lines that open a page: the page as "Section/Page", then its words.
const PAGES: [(&str, &str); 9] = [
    ("Home/Today", "Home"),
    ("Home/Search", "Search"),
    ("Stash/Clipboard", "Clipboard"),
    ("Stash/Shelf", "File shelf"),
    ("Time/Timers", "Timers"),
    ("PC/Quick", "Quick settings"),
    ("PC/Tasks", "Task manager"),
    ("Tools/Settings", "Settings"),
    ("Look/Colours", "Change the look"),
];

pub struct Tray {
    _icon: TrayIcon,
    pub startup: CheckMenuItem,
    pub hide: CheckMenuItem,
}

/// `chosen` hears the id of what was picked: a page, "open", "startup",
/// "hide" or "quit".
pub fn start(startup: bool, chosen: impl Fn(String) + Clone + Send + Sync + 'static) -> Option<Tray> {
    let menu = Menu::new();
    let line = || PredefinedMenuItem::separator();
    menu.append(&MenuItem::with_id("open", "Open Nivi", true, None)).ok()?;
    menu.append(&line()).ok()?;
    for (id, words) in PAGES {
        if id == "Tools/Settings" {
            menu.append(&line()).ok()?;
        }
        menu.append(&MenuItem::with_id(id, words, true, None)).ok()?;
    }
    menu.append(&line()).ok()?;
    let startup = CheckMenuItem::with_id("startup", "Start with Windows", true, startup, None);
    let hide = CheckMenuItem::with_id("hide", "Hide the island", true, false, None);
    menu.append(&startup).ok()?;
    menu.append(&hide).ok()?;
    menu.append(&line()).ok()?;
    menu.append(&MenuItem::with_id("quit", "Quit Nivi", true, None)).ok()?;

    let picked = chosen.clone();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| picked(event.id.0)));
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            chosen("open".into());
        }
    }));

    // The first icon in the program's own resources; see build.rs.
    let icon = TrayIconBuilder::new()
        .with_icon(Icon::from_resource(1, None).ok()?)
        .with_tooltip("Nivi")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .ok()?;
    Some(Tray { _icon: icon, startup, hide })
}
