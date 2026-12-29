// SPDX-License-Identifier: Apache-2.0

//! Type, size, spacing and radius roles and the active control density.
//! See `docs/k1.md` for adoption and compatibility.

use gpui::{App, BoxShadow, Global, Hsla, Pixels, Rems, SharedString, Styled, point, px, rems};

use crate::Tokens;

/// Which of [`FontFamilies`]' families a [`TextRole`] is set in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FamilySlot {
    Ui,
    Code,
    Title,
}

/// One row of the design's type table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextRole {
    pub family: FamilySlot,
    pub size: Pixels,
    pub line_height: Pixels,
    pub weight: u16,
}

impl TextRole {
    /// Apply all four type attributes to any GPUI styled element. Apply
    /// local refinements afterwards. The family follows live host preferences.
    pub fn apply<E: Styled>(self, element: E, cx: &App) -> E {
        let family = match cx.try_global::<FontFamilies>() {
            Some(families) => families.family(self.family, cx),
            None => FontFamilies::default().family(self.family, cx),
        };
        element
            .font_family(family)
            .text_size(self.size)
            .line_height(self.line_height)
            .font_weight(gpui::FontWeight(f32::from(self.weight)))
    }

    const fn new(family: FamilySlot, size: f32, line_height: f32, weight: u16) -> Self {
        Self {
            family,
            size: px(size),
            line_height: px(line_height),
            weight,
        }
    }
}

/// Type table: page title, 30/36, weight 400, in the title family.
pub const PAGE_TITLE: TextRole = TextRole::new(FamilySlot::Title, 30., 36., 400);
/// Type table: section heading, 15/20, weight 600.
pub const SECTION_HEADING: TextRole = TextRole::new(FamilySlot::Ui, 15., 20., 600);
/// Type table: UI heading, 13/18, weight 600.
pub const UI_HEADING: TextRole = TextRole::new(FamilySlot::Ui, 13., 18., 600);
/// Type table: UI body, 13/18, weight 400.
pub const UI_BODY: TextRole = TextRole::new(FamilySlot::Ui, 13., 18., 400);
/// Type table: UI label, 12/16, weight 500.
pub const UI_LABEL: TextRole = TextRole::new(FamilySlot::Ui, 12., 16., 500);
/// Type table: UI small, 11/14, weight 500.
pub const UI_SMALL: TextRole = TextRole::new(FamilySlot::Ui, 11., 14., 500);
/// Type table: code, 13/20, weight 400, in the code family.
pub const CODE: TextRole = TextRole::new(FamilySlot::Code, 13., 20., 400);
/// Type table: small code, 12/18, weight 400, in the code family.
pub const CODE_SMALL: TextRole = TextRole::new(FamilySlot::Code, 12., 18., 400);

/// The families the [`FamilySlot`]s resolve to. A host sets it as a GPUI
/// global. `None` for `code` means today's choice, `kiln_platform`'s
/// `mono_family(cx)` (the first installed monospace family), which needs an
/// `App` to look up, so it's resolved by [`FontFamilies::family`]. The
/// default is today's: the system UI font for `ui` and `title`, and that
/// monospace choice for `code`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontFamilies {
    pub ui: SharedString,
    pub code: Option<SharedString>,
    pub title: SharedString,
}

impl FontFamilies {
    /// The family `slot` names, resolving an unset `code` on `cx`.
    pub fn family(&self, slot: FamilySlot, cx: &App) -> SharedString {
        match slot {
            FamilySlot::Ui => self.ui.clone(),
            FamilySlot::Code => self
                .code
                .clone()
                .unwrap_or_else(|| kiln_platform::fonts::mono_family(cx)),
            FamilySlot::Title => self.title.clone(),
        }
    }
}

impl Default for FontFamilies {
    fn default() -> Self {
        Self {
            ui: SYSTEM_UI_FONT.into(),
            code: None,
            title: SYSTEM_UI_FONT.into(),
        }
    }
}

impl Global for FontFamilies {}

/// Apply a new set of type families to open windows. Existing hosts that
/// install a global directly and refresh their windows remain compatible.
pub fn set_font_families(cx: &mut App, families: FontFamilies) {
    if cx.try_global::<FontFamilies>().cloned().unwrap_or_default() != families {
        cx.set_global(families);
        cx.refresh_windows();
    }
}

/// GPUI's name for the platform's UI font, the family widgets inherit today.
const SYSTEM_UI_FONT: &str = ".SystemUIFont";

/// The space around control content. Density leaves text, icons and the
/// window's scale alone. Buttons, segments, fields, menus and tooltips opt in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ControlDensity {
    /// Existing Kiln geometry.
    #[default]
    Comfortable,
    /// Less space around the same content.
    Compact,
}

impl ControlDensity {
    /// Height of an unsized control. An explicit control size takes priority.
    pub fn height(self) -> Pixels {
        match self {
            Self::Comfortable => height::CONTROL,
            Self::Compact => height::CONTROL_SMALL,
        }
    }

    /// Base height for a popup item. Keep the legacy 24 px comfortable row.
    pub fn menu_row_height(self) -> Pixels {
        match self {
            Self::Comfortable => height::ROW,
            Self::Compact => height::CONTROL_SMALL,
        }
    }

    /// Vertical inset for each side of a tooltip. The font stays the same.
    pub fn tooltip_padding_y(self) -> Rems {
        match self {
            Self::Comfortable => rems(0.25),
            Self::Compact => rems(0.125),
        }
    }

    /// Insets for editable text, leaving more room for a value than a button label.
    pub fn field_padding_x(self) -> Rems {
        match self {
            Self::Comfortable => rems(0.5),
            Self::Compact => rems(0.375),
        }
    }

    /// Padding on each side of a label, in the window's rem units.
    pub fn padding_x(self) -> Rems {
        match self {
            Self::Comfortable => rems(0.75),
            Self::Compact => rems(0.5),
        }
    }
}

/// Editable surface, ink and selection roles for single-line fields.
/// Resolve from the active palette on each render to follow theme and contrast
/// changes. Existing themes can customize field ink through `tab.active_text`
/// and selection through `list.row_selected`, as before.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldColors {
    pub background: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub placeholder: Hsla,
    pub selection: Hsla,
}

impl FieldColors {
    /// The active field colors, including the readable placeholder role.
    /// [`Self::resolve`] is the raw-token alternative for custom controls.
    pub fn active(cx: &App, invalid: bool) -> Self {
        use crate::ActiveTheme as _;
        Self {
            placeholder: crate::LabelColors::active(cx).secondary,
            ..Self::resolve(&cx.theme().colors, invalid)
        }
    }

    /// A validation error changes the edge. Focus remains independently visible.
    pub fn resolve(colors: &Tokens<Hsla>, invalid: bool) -> Self {
        Self {
            background: colors.surface.background,
            border: if invalid {
                colors.status.error
            } else {
                colors.border.control
            },
            text: colors.tab.active_text,
            placeholder: colors.text.muted,
            selection: colors.list.row_selected,
        }
    }
}

struct ActiveDensity(ControlDensity);
impl Global for ActiveDensity {}

/// The app's current choice, comfortable until the host sets one.
pub fn control_density(cx: &App) -> ControlDensity {
    cx.try_global::<ActiveDensity>()
        .map_or(ControlDensity::default(), |d| d.0)
}

/// Apply the host's resolved user preference to open and future windows.
/// A repeated value leaves idle windows alone. Theme changes preserve density.
pub fn set_control_density(cx: &mut App, density: ControlDensity) {
    if control_density(cx) != density {
        cx.set_global(ActiveDensity(density));
        cx.refresh_windows();
    }
}

/// Spacing scale: the design's eight steps.
pub mod space {
    use gpui::{Pixels, px};
    /// Spacing scale: 2.
    pub const S2: Pixels = px(2.);
    /// Spacing scale: 4.
    pub const S4: Pixels = px(4.);
    /// Spacing scale: 6.
    pub const S6: Pixels = px(6.);
    /// Spacing scale: 8.
    pub const S8: Pixels = px(8.);
    /// Spacing scale: 12.
    pub const S12: Pixels = px(12.);
    /// Spacing scale: 16.
    pub const S16: Pixels = px(16.);
    /// Spacing scale: 24.
    pub const S24: Pixels = px(24.);
    /// Spacing scale: 40.
    pub const S40: Pixels = px(40.);
}

/// Radius table.
pub mod radius {
    use gpui::{Pixels, px};
    /// Radius table: fills, 2.
    pub const FILL: Pixels = px(2.);
    /// Radius table: controls, 4.
    pub const CONTROL: Pixels = px(4.);
    /// Radius table: menus, 6.
    pub const MENU: Pixels = px(6.);
    /// Radius table: floating surfaces, 10.
    pub const FLOAT: Pixels = px(10.);
}

/// Heights table.
pub mod height {
    use gpui::{Pixels, px};
    /// Heights table: title bar, 38.
    pub const TITLE_BAR: Pixels = px(38.);
    /// Heights table: tab strip, 34.
    pub const TAB_STRIP: Pixels = px(34.);
    /// Heights table: list and tree row, 24.
    pub const ROW: Pixels = px(24.);
    /// Heights table: menu row, 28.
    pub const MENU_ROW: Pixels = px(28.);
    /// Heights table: status bar, 24.
    pub const STATUS_BAR: Pixels = px(24.);
    /// Heights table: control, 26.
    pub const CONTROL: Pixels = px(26.);
    /// Heights table: small control, 22.
    pub const CONTROL_SMALL: Pixels = px(22.);
    /// Heights table: activity rail item, 32.
    pub const RAIL_ITEM: Pixels = px(32.);
    /// Debugger: the floating debug toolbar, 30 (22 px buttons in 4 px
    /// padding).
    pub const TOOLBAR: Pixels = px(30.);
}

/// Widths table.
pub mod width {
    use gpui::{Pixels, px};
    /// Widths table: activity rail, 42.
    pub const RAIL: Pixels = px(42.);
    /// Widths table: sidebar minimum, 232.
    pub const SIDEBAR_MIN: Pixels = px(232.);
    /// Widths table: sidebar default, 248.
    pub const SIDEBAR_DEFAULT: Pixels = px(248.);
    /// Debugger: the longest the run widget's label gets, 200.
    pub const TITLE_LABEL_MAX: Pixels = px(200.);
    /// Debugger: the Call Stack column's default width, 280.
    pub const CALL_STACK_DEFAULT: Pixels = px(280.);
}

/// Debugger: the glyphs' sizes, at 13 px code where they sit in the
/// editor's gutter (which scales them with the code, as its columns), and
/// as they are in Call Stack and Breakpoints rows.
pub mod glyph {
    use gpui::{Pixels, px};
    /// An icon or spinner in a labelled or square button.
    pub const BUTTON: Pixels = px(14.);
    /// An icon in a debugger control, 16.
    pub const ICON: Pixels = px(16.);
    /// A breakpoint's dot or ring, 12 across.
    pub const BREAKPOINT: Pixels = px(12.);
    /// A frame arrow's height, 10; it's [`BREAKPOINT`] wide.
    pub const ARROW_HEIGHT: Pixels = px(10.);
    /// Half a glyph: a frame arrow's body and its point, each 6 long.
    pub const HALF: Pixels = px(6.);
    /// A ring's or an outlined arrow's stroke, 2.
    pub const STROKE: Pixels = px(2.);
}

/// Widths table: bottom panel default height, 250.
pub const BOTTOM_PANEL_DEFAULT: Pixels = px(250.);

/// A drop shadow: offset, blur and the two black layers' opacities.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub y: Pixels,
    pub blur: Pixels,
    /// Opacity of the wide, soft layer's black.
    pub strong: f32,
    /// Opacity of the second layer's black.
    pub weak: f32,
}

/// Shadow row: floating surfaces, 0 12 32 at 55% / 14% black.
pub const SHADOW_FLOAT: Shadow = Shadow {
    y: px(12.),
    blur: px(32.),
    strong: 0.55,
    weak: 0.14,
};

/// The float shadow under a surface filled `fill`: [`SHADOW_FLOAT`], its
/// darker opacity on a dark fill and its lighter on a light one.
pub fn float_shadow(fill: Hsla) -> BoxShadow {
    let alpha = if fill.l > 0.5 {
        SHADOW_FLOAT.weak
    } else {
        SHADOW_FLOAT.strong
    };
    BoxShadow {
        color: gpui::hsla(0., 0., 0., alpha),
        offset: point(px(0.), SHADOW_FLOAT.y),
        blur_radius: SHADOW_FLOAT.blur,
        spread_radius: px(0.),
        inset: false,
    }
}

/// The design's look for what floats over content (menus, palettes,
/// prompts, popovers): the overlay fill, `surface.raised`, a 1 px edge in
/// `border.control` and [`float_shadow`]. Increase Contrast lifts
/// `border.control`, so the edge strengthens with it. Radii, padding and
/// layout stay the caller's.
///
/// ```ignore
/// div().float_surface("palette-frame", &cx.theme().colors).rounded_md()
/// ```
pub trait FloatSurface: Styled + Sized {
    /// The fill, the edge and the float shadow. `who` names the surface,
    /// in kebab-case, in kiln-ui's own tests' records and nowhere else.
    fn float_surface(self, who: &'static str, colors: &Tokens<Hsla>) -> Self {
        let shadows = vec![float_shadow(colors.surface.raised)];
        float_look(self, who, colors, shadows)
    }

    /// The fill and the edge with no shadow, for something as small as a
    /// tooltip, which a 32 px shadow would swamp.
    fn float_surface_flat(self, who: &'static str, colors: &Tokens<Hsla>) -> Self {
        float_look(self, who, colors, Vec::new())
    }
}

impl<E: Styled> FloatSurface for E {}

fn float_look<E: Styled>(
    element: E,
    who: &'static str,
    colors: &Tokens<Hsla>,
    shadows: Vec<BoxShadow>,
) -> E {
    let (fill, edge) = (colors.surface.raised, colors.border.control);
    #[cfg(test)]
    crate::tests::record_float(who, fill, edge, shadows.clone());
    #[cfg(not(test))]
    let _ = who;
    let element = element.bg(fill).border_1().border_color(edge);
    match shadows.is_empty() {
        true => element,
        false => element.shadow(shadows),
    }
}

/// A focus ring: stroke width and gap from the element.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FocusRing {
    pub width: Pixels,
    pub offset: Pixels,
}

/// Focus row: a 2 px ring, offset 1 px.
pub const FOCUS_RING: FocusRing = FocusRing {
    width: px(2.),
    offset: px(1.),
};
