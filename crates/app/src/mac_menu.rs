// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The menu bar at the top of the screen on macOS: Arke's commands by task. A menu holds at most
//! six commands and six submenus; the keys beside the entries are the key map's.

use arke_ui::keys;
use gpui::{App, Entity, KeyBinding, Menu, MenuItem, actions};

use crate::settings::SettingsStore;
use crate::workspace::OpenAbout;

actions!(mac, [HideArke, HideOthers, ShowAll]);

#[derive(Clone, Copy)]
enum Entry {
    /// A command of `commands.rs`, by its id.
    Cmd(&'static str),
    Line,
    /// A submenu: its title's locale key and its commands.
    Sub(&'static str, &'static [&'static str]),
    About,
    Hide,
    HideOthers,
    ShowAll,
}

use Entry::{Cmd, Line, Sub};

/// The menus: each title's locale key (`None`: the application's menu, which macOS names) and its
/// entries.
const BAR: &[(Option<&str>, &[Entry])] = &[
    (
        None,
        &[
            Entry::About,
            Line,
            Cmd("open_settings"),
            Line,
            Entry::Hide,
            Entry::HideOthers,
            Entry::ShowAll,
            Line,
            Cmd("quit"),
        ],
    ),
    (
        Some("macmenu.file"),
        &[
            Cmd("new_window"),
            Cmd("new_tab"),
            Cmd("new_folder"),
            Line,
            Cmd("quick_look"),
            Cmd("rename"),
            Cmd("properties"),
            Line,
            Sub(
                "macmenu.open",
                &[
                    "open_in_new_tab",
                    "open_in_split",
                    "open_location",
                    "open_terminal",
                ],
            ),
            Sub(
                "macmenu.tabs",
                &[
                    "duplicate_tab",
                    "close_tab",
                    "reopen_closed_tab",
                    "next_tab",
                    "prev_tab",
                    "open_workspaces",
                ],
            ),
            Sub("macmenu.other_pane", &["copy_to_peer", "move_to_peer"]),
            Sub("macmenu.delete", &["delete", "delete_permanently"]),
        ],
    ),
    (
        Some("macmenu.edit"),
        &[
            Cmd("undo"),
            Cmd("redo"),
            Line,
            Cmd("cut"),
            Cmd("copy"),
            Cmd("paste"),
            Cmd("select_all"),
            Line,
            Sub(
                "macmenu.more",
                &["invert_selection", "copy_as_path", "paste_shortcut"],
            ),
            Sub(
                "macmenu.shelf",
                &[
                    "add_to_shelf",
                    "show_shelf",
                    "shelf_copy_here",
                    "shelf_move_here",
                    "clear_shelf",
                ],
            ),
        ],
    ),
    (
        Some("macmenu.view"),
        &[
            Cmd("toggle_sidebar"),
            Cmd("toggle_split"),
            Cmd("toggle_preview_details"),
            Cmd("toggle_hidden"),
            Cmd("toggle_extensions"),
            Cmd("refresh"),
            Line,
            Sub(
                "macmenu.layout",
                &[
                    "view_details",
                    "view_list",
                    "view_columns",
                    "view_photos",
                    "view_icons_extra_large",
                    "view_icons",
                    "view_icons_medium",
                    "view_icons_small",
                ],
            ),
            Sub(
                "macmenu.list",
                &[
                    "toggle_tree",
                    "expand_all_groups",
                    "collapse_all_groups",
                    "fit_columns",
                ],
            ),
            Sub(
                "macmenu.panes",
                &[
                    "swap_panes",
                    "same_folder_in_other_pane",
                    "toggle_sync_browsing",
                    "compare_folders",
                    "focus_other_pane",
                ],
            ),
            Sub(
                "macmenu.tools",
                &[
                    "command_palette",
                    "edit_layout",
                    "read_status_line",
                    "open_setup_guide",
                ],
            ),
        ],
    ),
    (
        Some("macmenu.go"),
        &[
            Cmd("go_back"),
            Cmd("go_forward"),
            Cmd("go_up"),
            Cmd("go_home"),
            Cmd("go_to_folder"),
            Cmd("focus_path_bar"),
            Line,
            Sub(
                "macmenu.search",
                &[
                    "focus_filter",
                    "focus_search",
                    "focus_computer_search",
                    "toggle_search_mode",
                ],
            ),
            Sub(
                "macmenu.focus",
                &[
                    "focus_next_region",
                    "focus_prev_region",
                    "focus_next_stop",
                    "focus_prev_stop",
                ],
            ),
        ],
    ),
];

/// Sets the menu bar and keeps its texts in step with the settings (the language). Does nothing
/// off macOS.
pub(crate) fn init(store: &Entity<SettingsStore>, cx: &mut App) {
    if !keys::MAC {
        return;
    }
    cx.on_action(|_: &HideArke, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.set_menus(menus(cx));
    // The bar is set again when a text or a key of it may have changed.
    let read_bar = |store: &Entity<SettingsStore>, cx: &App| {
        (texts(cx), store.read(cx).settings.shortcuts.clone())
    };
    let mut shown = read_bar(store, cx);
    cx.observe(store, move |store, cx| {
        let now = read_bar(&store, cx);
        if now != shown {
            shown = now;
            cx.set_menus(menus(cx));
        }
    })
    .detach();
}

/// The keys of the entries that aren't commands, which the key map's rebuild drops.
pub(crate) fn bindings() -> Vec<KeyBinding> {
    if !keys::MAC {
        return Vec::new();
    }
    vec![
        KeyBinding::new("cmd-h", HideArke, None),
        // Finder's "Go to Folder"; Command+L, as elsewhere, works too.
        KeyBinding::new("cmd-shift-g", crate::explorer::FocusPathBar, None),
        KeyBinding::new("alt-cmd-h", HideOthers, None),
    ]
}

/// Every text the bar shows, to tell when it has to be set again.
fn texts(cx: &App) -> Vec<String> {
    fn walk(items: &[MenuItem], out: &mut Vec<String>) {
        for item in items {
            match item {
                MenuItem::Action { name, .. } => out.push(name.to_string()),
                MenuItem::Submenu(menu) => {
                    out.push(menu.name.to_string());
                    walk(&menu.items, out);
                }
                MenuItem::Separator | MenuItem::SystemMenu(_) => {}
            }
        }
    }
    let mut out = Vec::new();
    for menu in menus(cx) {
        out.push(menu.name.to_string());
        walk(&menu.items, &mut out);
    }
    out
}

fn command(id: &str, cx: &App) -> Option<MenuItem> {
    let command = crate::commands::find(id)?;
    Some(MenuItem::Action {
        name: command.label(cx).into(),
        action: command.action(),
        os_action: None,
        checked: false,
        disabled: false,
    })
}

fn item(entry: Entry, cx: &App) -> Option<MenuItem> {
    Some(match entry {
        Cmd(id) => return command(id, cx),
        Line => MenuItem::separator(),
        Sub(title, ids) => MenuItem::Submenu(
            Menu::new(t!(title).into_owned()).items(ids.iter().filter_map(|id| command(id, cx))),
        ),
        Entry::About => MenuItem::action(t!("macmenu.about").into_owned(), OpenAbout),
        Entry::Hide => MenuItem::action(t!("macmenu.hide").into_owned(), HideArke),
        Entry::HideOthers => MenuItem::action(t!("macmenu.hide_others").into_owned(), HideOthers),
        Entry::ShowAll => MenuItem::action(t!("macmenu.show_all").into_owned(), ShowAll),
    })
}

fn menus(cx: &App) -> Vec<Menu> {
    BAR.iter()
        .map(|(title, entries)| {
            let name =
                title.map_or_else(|| crate::brand::NAME.to_owned(), |key| t!(key).into_owned());
            Menu::new(name).items(entries.iter().filter_map(|entry| item(*entry, cx)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Six commands and six submenus at most, and no submenu of one.
    #[test]
    fn menus_keep_to_their_size() {
        for (title, entries) in BAR {
            let subs: Vec<_> = entries
                .iter()
                .filter_map(|e| match e {
                    Sub(_, ids) => Some(ids.len()),
                    _ => None,
                })
                .collect();
            let direct = entries
                .iter()
                .filter(|e| !matches!(e, Line | Sub(..)))
                .count();
            assert!(direct <= 6, "{title:?} has {direct} direct entries");
            assert!(subs.len() <= 6, "{title:?}");
            assert!(subs.iter().all(|n| *n >= 2), "{title:?}");
        }
    }

    /// Every command is in the bar once; taking over Windows' folders isn't one macOS has, and a
    /// global key's command runs from outside Arke.
    #[test]
    fn every_command_is_in_the_bar_once() {
        let mut listed: Vec<&str> = BAR
            .iter()
            .flat_map(|(_, entries)| entries.iter())
            .flat_map(|e| match e {
                Cmd(id) => vec![*id],
                Sub(_, ids) => ids.to_vec(),
                _ => Vec::new(),
            })
            .collect();
        listed.sort_unstable();
        let mut wanted: Vec<&str> = crate::commands::COMMANDS
            .iter()
            .filter(|c| !c.global && c.id != "toggle_takeover")
            .map(|c| c.id)
            .collect();
        wanted.sort_unstable();
        assert_eq!(listed, wanted);
    }
}
