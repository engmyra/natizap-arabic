//! A list of actions that floats over the window, e.g. on a right click.
//! An entry can open a submenu beside the menu, as a flyout panel to its
//! right (to its left when the window has no room on the right), while
//! the menu itself stays showing.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    App, Div, MouseButton, Pixels, Point, SharedString, Window, anchored, deferred, div, px, rgb,
    svg,
};

use crate::Icon;
use crate::components::separator::separator;
use crate::motion::rise_in;
use crate::theme::{ActiveTheme as _, Theme};

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

enum Entry {
    Action {
        icon: Icon,
        label: SharedString,
        danger: bool,
        on_select: Handler,
    },
    /// An entry whose submenu is showing beside the menu, or would on
    /// hover or a press: `open` says it is the one showing.
    Submenu {
        icon: Icon,
        label: SharedString,
        open: bool,
        on_open: Handler,
    },
    Separator,
}

impl Entry {
    /// How tall the entry draws, for placing a flyout beside its parent.
    fn height(&self) -> f32 {
        match self {
            Self::Action { .. } | Self::Submenu { .. } => ROW_HEIGHT,
            Self::Separator => SEPARATOR_HEIGHT,
        }
    }

    fn label(&self) -> Option<&str> {
        match self {
            Self::Action { label, .. } | Self::Submenu { label, .. } => Some(label),
            Self::Separator => None,
        }
    }
}

/// How tall one action row is.
const ROW_HEIGHT: f32 = 34.0;
/// How tall a separator draws, its hairline and the room around it.
const SEPARATOR_HEIGHT: f32 = 9.0;
/// The least wide a menu draws; a long entry grows it past this.
const LEAST_WIDTH: f32 = 224.0;
/// The room between a menu and its flyout.
const FLYOUT_GAP: f32 = 4.0;

/// A menu of actions. Build it with [`Menu::new`], then show it where the
/// user clicked with [`Menu::at`], or inline (as the gallery does).
#[derive(IntoElement)]
pub struct Menu {
    entries: Vec<Entry>,
    on_dismiss: Option<Handler>,
    /// The submenu showing beside this menu, and whether it flipped to
    /// the left for want of room on the right.
    flyout: Option<(Box<Menu>, bool)>,
}

impl std::fmt::Debug for Menu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Menu")
            .field("entries", &self.entries.len())
            .finish_non_exhaustive()
    }
}

impl Default for Menu {
    fn default() -> Self {
        Self::new()
    }
}

impl Menu {
    /// An empty menu.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            on_dismiss: None,
            flyout: None,
        }
    }

    /// An action; picking it runs `on_select`.
    #[must_use]
    pub fn action(
        mut self,
        icon: Icon,
        label: impl Into<SharedString>,
        on_select: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.entries.push(Entry::Action {
            icon,
            label: label.into(),
            danger: false,
            on_select: Rc::new(on_select),
        });
        self
    }

    /// An action that destroys something, set apart in the alert color.
    #[must_use]
    pub fn danger(
        mut self,
        icon: Icon,
        label: impl Into<SharedString>,
        on_select: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.entries.push(Entry::Action {
            icon,
            label: label.into(),
            danger: true,
            on_select: Rc::new(on_select),
        });
        self
    }

    /// An entry opening a submenu beside the menu: hovering or pressing
    /// it runs `on_open`, which shows the submenu with
    /// [`Menu::flyout`]; `open` marks it while its submenu shows. The
    /// chevron saying a submenu opens is drawn for the caller.
    #[must_use]
    pub fn submenu(
        mut self,
        icon: Icon,
        label: impl Into<SharedString>,
        open: bool,
        on_open: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.entries.push(Entry::Submenu {
            icon,
            label: label.into(),
            open,
            on_open: Rc::new(on_open),
        });
        self
    }

    /// Shows `submenu` as a flyout panel beside this menu, its first row
    /// level with the open submenu entry: to the right, or to the left
    /// when `flipped`. The caller flips it when the window has no room
    /// on the right (see [`Menu::estimated_width`]) and anchors the pair
    /// so this menu stays where it was clicked. Pressing outside both
    /// panels dismisses, as pressing outside the menu alone does.
    #[must_use]
    pub fn flyout(mut self, submenu: Menu, flipped: bool) -> Self {
        self.flyout = Some((Box::new(submenu), flipped));
        self
    }

    /// How wide the menu will draw, near enough to place a flyout beside
    /// it: its least width, or room for its longest entry. The panel
    /// itself sizes to its entries; this only guides the placing.
    #[must_use]
    pub fn estimated_width(&self) -> Pixels {
        let longest = self
            .entries
            .iter()
            .filter_map(Entry::label)
            .map(|label| label.chars().count())
            .max()
            .unwrap_or(0);
        // The icon, the gaps and the padding around the text, at about
        // seven pixels a character of 14px text.
        px((longest as f32 * 7.0 + 84.0).clamp(LEAST_WIDTH, 380.0))
    }

    /// A hairline between groups of actions.
    #[must_use]
    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
        self
    }

    /// Runs `on_dismiss` when the user presses outside the menu.
    #[must_use]
    pub fn on_dismiss(mut self, on_dismiss: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(on_dismiss));
        self
    }

    /// The menu floating at `position` in the window, kept inside the
    /// window when the click was near an edge.
    #[must_use]
    pub fn at(self, position: Point<Pixels>) -> impl IntoElement {
        deferred(
            anchored()
                .position(position)
                .snap_to_window_with_margin(px(8.0))
                .child(rise_in("menu-in", div().child(self), 6.0)),
        )
        .with_priority(1)
    }
}

impl Menu {
    /// The menu rising from `position`, its bottom left corner there: for
    /// a button at the window's foot, such as the composer's.
    #[must_use]
    pub fn above(self, position: Point<Pixels>) -> impl IntoElement {
        deferred(
            anchored()
                .anchor(gpui::Anchor::BottomLeft)
                .position(position)
                .snap_to_window_with_margin(px(8.0))
                .child(rise_in("menu-in", div().child(self), 6.0)),
        )
        .with_priority(1)
    }
}

impl RenderOnce for Menu {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let on_dismiss = self.on_dismiss;
        let flyout = self.flyout;
        // The flyout's first row sits level with the entry that opened
        // it; the anchored pair is kept inside the window as a whole, so
        // a flyout that would run off the bottom is clamped up with it.
        let level = self
            .entries
            .iter()
            .take_while(|entry| !matches!(entry, Entry::Submenu { open: true, .. }))
            .map(Entry::height)
            .sum::<f32>();
        let main_panel = panel(self.entries, theme);
        let beside = flyout.map(|(submenu, flipped)| {
            let flyout_panel = div()
                .pt(px(level.max(0.0)))
                .child(panel(submenu.entries, theme));
            (flyout_panel, flipped)
        });
        let mut pair = div()
            .id("menu")
            .flex()
            .items_start()
            .gap(px(FLYOUT_GAP))
            // Pressing outside both panels dismisses; a press on either
            // is inside, so picking from the flyout keeps the pair.
            .when_some(on_dismiss, |pair, on_dismiss| {
                pair.on_mouse_down_out(move |_, window, cx| on_dismiss(window, cx))
            });
        pair = match beside {
            Some((flyout, true)) => pair.child(flyout).child(main_panel),
            Some((flyout, false)) => pair.child(main_panel).child(flyout),
            None => pair.child(main_panel),
        };
        pair
    }
}

/// One menu panel: its entries on glass.
fn panel(entries: Vec<Entry>, theme: Theme) -> Div {
    div()
        // Grows past its usual width for a long item, as translations
        // often are, rather than letting it spill out.
        .min_w(px(LEAST_WIDTH))
        .py_1()
        .flex()
        .flex_col()
        .rounded_xl()
        .bg(rgb(theme.panel))
        .map(|surface| theme.glass(surface))
        .occlude()
        .children(
            entries
                .into_iter()
                .enumerate()
                .map(|(index, entry)| match entry {
                    Entry::Separator => div().mx_3().my_1().child(separator(theme)),
                    Entry::Action {
                        icon,
                        label,
                        danger,
                        on_select,
                    } => action_row(index, icon, label, danger, on_select, theme),
                    Entry::Submenu {
                        icon,
                        label,
                        open,
                        on_open,
                    } => submenu_row(index, icon, label, open, on_open, theme),
                }),
        )
}

fn action_row(
    index: usize,
    icon: Icon,
    label: SharedString,
    danger: bool,
    on_select: Handler,
    theme: Theme,
) -> Div {
    let (ink, glyph) = if danger {
        (theme.alert, theme.alert)
    } else {
        (theme.text, theme.muted)
    };
    div().px_1().child(
        div()
            .id(("menu-action", index))
            .h(px(ROW_HEIGHT))
            .px_3()
            .flex()
            .items_center()
            .gap_3()
            .rounded_md()
            .text_size(px(14.0))
            .text_color(rgb(ink))
            .cursor_pointer()
            .hover(|row| row.bg(rgb(theme.raised)))
            // On press, so the action runs even when the press also counts
            // as a click outside another floating element.
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                on_select(window, cx);
            })
            .child(
                svg()
                    .path(icon.path())
                    .size(px(16.0))
                    .flex_none()
                    .text_color(rgb(glyph)),
            )
            .child(label),
    )
}

/// A submenu's parent entry: lit while its flyout shows, opening it on
/// hover or a press, with a chevron saying more opens beside it.
fn submenu_row(
    index: usize,
    icon: Icon,
    label: SharedString,
    open: bool,
    on_open: Handler,
    theme: Theme,
) -> Div {
    let hovered = Rc::clone(&on_open);
    div().px_1().child(
        div()
            .id(("menu-submenu", index))
            .h(px(ROW_HEIGHT))
            .px_3()
            .flex()
            .items_center()
            .gap_3()
            .rounded_md()
            .text_size(px(14.0))
            .text_color(rgb(theme.text))
            .cursor_pointer()
            .when(open, |row| row.bg(rgb(theme.raised)))
            .hover(|row| row.bg(rgb(theme.raised)))
            // Hovering another parent swaps the flyout to it; pressing
            // opens it too, for a pointer that arrived without hovering.
            .on_hover(move |hovered_now, window, cx| {
                if *hovered_now {
                    hovered(window, cx);
                }
            })
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                on_open(window, cx);
            })
            .child(
                svg()
                    .path(icon.path())
                    .size(px(16.0))
                    .flex_none()
                    .text_color(rgb(theme.muted)),
            )
            .child(div().flex_1().child(label))
            .child(
                svg()
                    .path(Icon::ChevronRight.path())
                    .size(px(14.0))
                    .flex_none()
                    .text_color(rgb(theme.muted)),
            ),
    )
}
