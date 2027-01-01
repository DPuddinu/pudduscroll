use eframe::egui::{Key, KeyboardShortcut, Modifiers};

pub(super) const COUNT: usize = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Command {
    NewCarousel = 0,
    Settings = 1,
    Export = 2,
    Undo = 3,
    Redo = 4,
    Delete = 5,
    AddFrame = 6,
    AddCanvas = 7,
    ToggleGrid = 8,
    Home = 9,
    Paste = 10,
}

impl Command {
    pub const ALL: [Self; COUNT] = [
        Self::NewCarousel,
        Self::Settings,
        Self::Export,
        Self::Undo,
        Self::Redo,
        Self::Delete,
        Self::AddFrame,
        Self::AddCanvas,
        Self::ToggleGrid,
        Self::Home,
        Self::Paste,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        spec(self).label
    }

    #[must_use]
    pub const fn id(self) -> &'static str {
        spec(self).id
    }

    #[must_use]
    pub const fn rebindable(self) -> bool {
        spec(self).rebindable
    }

    pub(super) const fn index(self) -> usize {
        self as usize
    }

    pub(super) const fn default_shortcut(self) -> KeyboardShortcut {
        let spec = spec(self);
        KeyboardShortcut::new(spec.modifiers, spec.key)
    }

    pub(super) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|command| command.id() == id)
    }
}

struct Spec {
    id: &'static str,
    label: &'static str,
    modifiers: Modifiers,
    key: Key,
    rebindable: bool,
}

const fn spec(command: Command) -> Spec {
    match command {
        Command::NewCarousel => Spec {
            id: "new-carousel",
            label: "New carousel",
            modifiers: Modifiers::COMMAND,
            key: Key::N,
            rebindable: true,
        },
        Command::Settings => Spec {
            id: "settings",
            label: "Settings",
            modifiers: Modifiers::COMMAND,
            key: Key::Comma,
            rebindable: true,
        },
        Command::Export => Spec {
            id: "export",
            label: "Export",
            modifiers: Modifiers::COMMAND,
            key: Key::E,
            rebindable: true,
        },
        Command::Undo => Spec {
            id: "undo",
            label: "Undo",
            modifiers: Modifiers::COMMAND,
            key: Key::Z,
            rebindable: true,
        },
        Command::Redo => Spec {
            id: "redo",
            label: "Redo",
            modifiers: Modifiers::COMMAND.plus(Modifiers::SHIFT),
            key: Key::Z,
            rebindable: true,
        },
        Command::Delete => Spec {
            id: "delete",
            label: "Delete",
            modifiers: Modifiers::NONE,
            key: Key::Delete,
            rebindable: true,
        },
        Command::AddFrame => Spec {
            id: "add-frame",
            label: "Add frame",
            modifiers: Modifiers::NONE,
            key: Key::F,
            rebindable: true,
        },
        Command::AddCanvas => Spec {
            id: "add-canvas",
            label: "Add canvas",
            modifiers: Modifiers::NONE,
            key: Key::CloseBracket,
            rebindable: true,
        },
        Command::ToggleGrid => Spec {
            id: "toggle-grid",
            label: "Toggle grid",
            modifiers: Modifiers::NONE,
            key: Key::G,
            rebindable: true,
        },
        Command::Home => Spec {
            id: "home",
            label: "Home",
            modifiers: Modifiers::COMMAND,
            key: Key::H,
            rebindable: true,
        },
        Command::Paste => Spec {
            id: "paste",
            label: "Paste image",
            modifiers: Modifiers::COMMAND,
            key: Key::V,
            rebindable: false,
        },
    }
}
