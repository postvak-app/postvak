//! The message actions without a toolkit: their buttons, names, hints and labels, and when they are enabled. The window
//! draws them at the top of the reading pane, with their labels while several messages are selected.
use postvak_core::rules::Action;

use super::icons;
use super::state::{App, UiAction, View};

/// An icon button: its glyph, its accessible name, its hover hint, the label it shows for a selection, and what a click
/// does.
pub(crate) struct Button {
    pub icon: &'static str,
    pub name: &'static str,
    pub hint: &'static str,
    pub label: &'static str,
    pub action: UiAction,
}

/// The hover hint of the search field.
pub(crate) const SEARCH_HINT: &str = "Search · /";

/// The hover hint of the New message button, with its key.
pub(crate) fn new_mail_hint() -> &'static str {
    if cfg!(target_os = "macos") {
        "New message · Cmd+N"
    } else {
        "New message · Ctrl+N"
    }
}

/// The key the New message button shows.
pub(crate) fn new_mail_key() -> &'static str {
    if cfg!(target_os = "macos") {
        "Cmd N"
    } else {
        "Ctrl N"
    }
}

/// How many of `buttons` move the message; the rest, its flag and read state, follow a divider.
pub(crate) const MOVING: usize = 4;

/// The message actions, left to right. In the Archive folder the archive button moves back to the inbox, and in the
/// Junk folder the junk button reports not junk.
pub(crate) fn buttons(app: &App) -> [Button; 6] {
    let in_archive =
        matches!(&app.view, View::Folder { account, folder } if app.is_archive(*account, folder));
    let (icon, name, hint, label) = if in_archive {
        (
            icons::INBOX,
            "Unarchive message",
            "Move to inbox · e",
            "Unarchive",
        )
    } else {
        (icons::ARCHIVE, "Archive message", "Archive · e", "Archive")
    };
    let button = |icon, name, hint, label, action| Button {
        icon,
        name,
        hint,
        label,
        action,
    };
    [
        button(icon, name, hint, label, UiAction::Act(Action::Archive)),
        button(
            icons::MOVE,
            "Move message",
            "Move · m",
            "Move",
            UiAction::OpenMovePicker,
        ),
        button(
            icons::TRASH,
            "Delete message",
            "Delete · #",
            "Delete",
            UiAction::Act(Action::Trash),
        ),
        junk_button(app),
        button(
            icons::FLAG,
            "Flag message",
            "Flag · s",
            "Flag",
            UiAction::ToggleFlag,
        ),
        button(
            icons::MARK_UNREAD,
            "Mark read or unread",
            "Read or unread · u",
            "Read/unread",
            UiAction::ToggleRead,
        ),
    ]
}

fn junk_button(app: &App) -> Button {
    let (icon, name, hint, label) = if app.shows_junk() {
        (icons::INBOX, "Not junk message", "Not junk · !", "Not junk")
    } else {
        (icons::JUNK, "Junk message", "Junk · !", "Junk")
    };
    Button {
        icon,
        name,
        hint,
        label,
        action: UiAction::Act(Action::Junk),
    }
}

/// The actions need a row, and a closed move picker: an action would move the cursor, and the picker would then
/// move a different message.
pub(crate) fn enabled(app: &App) -> bool {
    app.view.lists_mail() && !app.list.rows.is_empty() && app.move_picker.is_none()
}

#[cfg(test)]
mod tests {
    use crate::state::{UiAction, View};
    use crate::test_support::{Fixture, Open, message, work};
    use postvak_core::rules::Action;

    fn enabled(open: &Open, label: &str) -> bool {
        open.get(label).accessible_enabled().unwrap()
    }

    #[test]
    fn the_actions_are_enabled_on_a_row_and_gone_outside_a_folder() {
        let fx = Fixture::new(&["work"]);
        fx.add("work", message("INBOX", 1, "hello"));
        let (open, _wires) = fx.window();
        for name in [
            "Archive message",
            "Move message",
            "Delete message",
            "Flag message",
            "Mark read or unread",
        ] {
            assert!(enabled(&open, name), "{name}");
        }
        assert_eq!(open.find("Search").len(), 1);
        open.with(|live| live.app.apply(UiAction::SelectView(View::Rules)));
        for name in [
            "Archive message",
            "Move message",
            "Delete message",
            "Flag message",
            "Mark read or unread",
            "Search",
        ] {
            assert!(open.find(name).is_empty(), "{name}");
        }
    }

    #[test]
    fn the_actions_are_disabled_while_the_move_picker_is_open() {
        let fx = Fixture::new(&["work"]);
        fx.folder("work", "Receipts", None);
        fx.add("work", message("INBOX", 1, "hello"));
        let (open, _wires) = fx.window();
        open.press("m");
        assert!(open.with(|live| live.app.move_picker.is_some()));
        assert!(!enabled(&open, "Archive message"));
    }

    #[test]
    fn the_archive_button_archives_the_cursor_row() {
        let fx = Fixture::new(&["work"]);
        fx.add("work", message("INBOX", 1, "hello"));
        let (open, wires) = fx.window();
        open.click("Archive message");
        assert_eq!(wires.sent(), [work("INBOX", &[1], Action::Archive)]);
        assert!(open.with(|live| live.app.list.rows.is_empty()));
    }

    #[test]
    fn in_the_archive_the_archive_button_moves_the_row_back_to_the_inbox() {
        let fx = Fixture::new(&["work"]);
        fx.folder("work", "Archive", Some("Archive"));
        fx.add("work", message("Archive", 1, "hello"));
        let (open, wires) = fx.window();
        open.click("Archive");
        assert!(open.find("Archive message").is_empty());
        open.click("Unarchive message");
        assert_eq!(
            wires.sent(),
            [work("Archive", &[1], Action::Move("INBOX".into()))]
        );
    }

    #[test]
    fn the_junk_button_reports_junk_and_in_the_junk_folder_not_junk() {
        let fx = Fixture::new(&["work"]);
        fx.folder("work", "Spam", Some("Junk"));
        fx.add("work", message("INBOX", 1, "hello"));
        fx.add("work", message("Spam", 2, "offer"));
        let (open, wires) = fx.window();
        open.click("Junk message");
        open.click("Spam");
        assert!(open.find("Junk message").is_empty());
        open.click("Not junk message");
        assert_eq!(
            wires.sent(),
            [
                work("INBOX", &[1], Action::Junk),
                work("Spam", &[2], Action::NotJunk)
            ]
        );
    }

    #[test]
    fn the_search_button_opens_search() {
        let fx = Fixture::new(&["work"]);
        let (open, _wires) = fx.window();
        open.click("Search");
        assert_eq!(
            open.with(|live| live.app.search.clone()),
            Some(String::new())
        );
    }
}
