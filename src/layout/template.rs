//! Components whose inside is written in the layout XML.
//!
//! A component (`<days>`, `<clock>`, `<system>`, `<battery>`, `<sky>`,
//! `<news>`) supplies data; what is drawn and where comes from a small tree
//! of building blocks written inside it: `box`, `row`, `column`, `text`,
//! `digits`, `icon`, `bar`, `line`, `moon`, `events`, `headlines` and
//! `spacer`. Values are inserted with `{name}`, and `if` / `<when>` switch
//! on conditions such as `today` or `warning`. Which values and conditions
//! exist depends on the component.

use super::source::XmlElement;
use super::{fill_template, format_percent, parse_color, parse_percent, Direction, SystemItem};

/// A component and the element drawn for it (for each day, drive or
/// device where it repeats).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    pub scope: Scope,
    pub body: Element,
    /// The element as read (after `<use>` is expanded and short forms are
    /// written out), without its weight: written back by compile-layout.
    pub xml: XmlCopy,
}

/// What a component supplies, with its settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    Days(DaysSettings),
    Clock,
    System(SystemSettings),
    Battery(BatterySettings),
    Sky(SkySettings),
    News,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeKind {
    Day,
    Clock,
    System,
    Battery,
    Sky,
    News,
}

impl Scope {
    pub fn kind(&self) -> ScopeKind {
        match self {
            Scope::Days(_) => ScopeKind::Day,
            Scope::Clock => ScopeKind::Clock,
            Scope::System(_) => ScopeKind::System,
            Scope::Battery(_) => ScopeKind::Battery,
            Scope::Sky(_) => ScopeKind::Sky,
            Scope::News => ScopeKind::News,
        }
    }
}

/// Days of one calendar week, each drawn from the same cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaysSettings {
    /// 0 = this week, 1 = next, 2 = the week after.
    pub week: u8,
    pub day_offset: u8,
    pub day_count: u8,
    /// Width ratio of each shown day, in display order. Empty: equal.
    pub weights: Vec<u32>,
    /// Space between cells; `None` keeps the built-in spacing.
    pub gap: Option<Length>,
}

/// Items repeated side by side (drives, devices).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Repeat {
    /// Width of each item; `None` uses the item's natural width.
    pub item_width: Option<Length>,
    pub gap: Length,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemSettings {
    pub items: Vec<SystemItem>,
    /// Drive letters to show; `None` shows every fixed drive.
    pub drives: Option<Vec<char>>,
    pub warning_at: u8,
    pub critical_at: u8,
    pub cpu_label: String,
    pub memory_label: String,
    /// May use {drive}.
    pub disk_label: String,
    pub uptime_label: String,
    pub repeat: Repeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatterySettings {
    pub warning_at: u8,
    pub critical_at: u8,
    pub repeat: Repeat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkySettings {
    pub rain_highlight_at: u8,
    pub moon_names: [String; super::MOON_PHASES],
}

/// A plain copy of an XML element, attributes sorted by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlCopy {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<XmlCopy>,
}

/// A percentage of the canvas height, or the layout's inner-padding, half
/// of it or a multiple ("inner", "inner/2", "inner*3").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Length {
    Percent(u32),
    /// Halves of the inner padding.
    HalfInner(u8),
    /// Only as a spacer's size: pulls what follows back by this
    /// percentage, so it overlaps what came before.
    Back(u32),
}

impl Length {
    pub const ZERO: Length = Length::Percent(0);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// Share of the parent's free space; `None` takes its natural size.
    pub weight: Option<u32>,
    /// Shown only when one of these holds. Empty: always.
    pub show_if: Vec<Condition>,
    pub kind: ElementKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElementKind {
    Box(BoxElement),
    Stack(StackElement),
    Text(TextElement),
    Digits(DigitsElement),
    Icon(IconElement),
    Bar(BarElement),
    Line(LineElement),
    Moon(MoonElement),
    Events(EventsElement),
    Headlines(HeadlinesElement),
    /// Empty space of a fixed size, or of its weight.
    Spacer(Option<Length>),
}

/// An outlined, filled area whose children are stacked top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoxElement {
    pub stroke: Option<Color>,
    pub fill: Option<Color>,
    /// Outline width; `None` uses the panels' width.
    pub border: Option<Length>,
    pub padding: Length,
    pub gap: Length,
    pub whens: Vec<When>,
    pub children: Vec<Element>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackElement {
    pub direction: Direction,
    pub gap: Length,
    /// Placement across the stack (vertical in a row).
    pub align: Align,
    /// Placement along the stack when nothing has a weight.
    pub justify: Align,
    pub children: Vec<Element>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextElement {
    pub value: String,
    pub size: u32,
    pub color: Color,
    pub align: Align,
    /// Typeface; `None` uses the layout's font.
    pub font: Option<&'static str>,
    /// 100 (thin) to 900 (black); 400 is regular.
    pub font_weight: i32,
}

/// The 5x7 bitmap characters of the clock and dates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigitsElement {
    pub value: String,
    /// Height of the characters.
    pub size: u32,
    pub color: Color,
    pub align: Align,
    /// Shrinks to fit the width (true) or keeps its size and runs over.
    pub shrink: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconKind {
    /// value: a weather description such as "晴れ 9° / 2°".
    Weather,
    /// value: keyboard, mouse, headphones, gamepad or other.
    Device,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconElement {
    pub kind: IconKind,
    pub value: String,
    pub size: u32,
}

/// A horizontal gauge of the item's percentage (load, charge).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarElement {
    /// Thickness.
    pub size: u32,
    /// Width; `None` fills the parent's width.
    pub length: Option<Length>,
    pub color: Color,
    pub track: Color,
}

/// A line across the parent: horizontal in a column, vertical in a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineElement {
    /// Thickness; `None` is one pixel.
    pub size: Option<Length>,
    pub color: Color,
}

/// Today's moon, lit by its age.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoonElement {
    pub size: u32,
    /// The unlit part; `None` is a faint muted color.
    pub dark: Option<Color>,
    /// The lit part; `None` is the layout's icon-moon.
    pub light: Option<Color>,
}

/// The day's events, one per line, with a "more" line when not all fit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventsElement {
    /// Most events shown; `None` shows as many as fit.
    pub max: Option<u32>,
    pub size: u32,
    pub line_gap: Length,
    pub color: Color,
    pub more: String,
    pub more_color: Color,
}

/// News headlines in columns, filled top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadlinesElement {
    pub max: Option<u32>,
    pub columns: u8,
    pub size: u32,
    pub line_gap: Length,
    pub column_gap: Length,
    pub color: Color,
    /// Line between columns; `None` draws none.
    pub divider: Option<Color>,
    /// Shown when there are no headlines.
    pub empty: String,
    pub empty_color: Color,
}

/// Attributes that change while a condition holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct When {
    pub test: Condition,
    pub stroke: Option<Color>,
    pub fill: Option<Color>,
    /// Percent by which everything inside fades toward the fill.
    pub fade: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Condition {
    pub negated: bool,
    pub test: Test,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Test {
    Today,
    Past,
    Future,
    Saturday,
    Sunday,
    Holiday,
    Weather,
    Events,
    FirstColumn,
    MonthStart,
    Gauge,
    Warning,
    Critical,
    RainHigh,
    Stale,
    Headlines,
    Attribution,
}

const TESTS: [(&str, Test); 17] = [
    ("today", Test::Today),
    ("past", Test::Past),
    ("future", Test::Future),
    ("saturday", Test::Saturday),
    ("sunday", Test::Sunday),
    ("holiday", Test::Holiday),
    ("weather", Test::Weather),
    ("events", Test::Events),
    ("first-column", Test::FirstColumn),
    ("month-start", Test::MonthStart),
    ("gauge", Test::Gauge),
    ("warning", Test::Warning),
    ("critical", Test::Critical),
    ("rain-high", Test::RainHigh),
    ("stale", Test::Stale),
    ("headlines", Test::Headlines),
    ("attribution", Test::Attribution),
];

impl ScopeKind {
    fn name(self) -> &'static str {
        match self {
            ScopeKind::Day => "days",
            ScopeKind::Clock => "clock",
            ScopeKind::System => "system",
            ScopeKind::Battery => "battery",
            ScopeKind::Sky => "sky",
            ScopeKind::News => "news",
        }
    }

    /// Conditions a component can answer.
    fn tests(self) -> &'static [Test] {
        match self {
            ScopeKind::Day => &[
                Test::Today,
                Test::Past,
                Test::Future,
                Test::Saturday,
                Test::Sunday,
                Test::Holiday,
                Test::Weather,
                Test::Events,
                Test::FirstColumn,
                Test::MonthStart,
            ],
            ScopeKind::Clock => &[],
            ScopeKind::System => &[Test::Gauge, Test::Warning, Test::Critical],
            ScopeKind::Battery => &[Test::Warning, Test::Critical],
            ScopeKind::Sky => &[Test::RainHigh],
            ScopeKind::News => &[Test::Stale, Test::Headlines, Test::Attribution],
        }
    }

    /// Values `{name}` may insert, with sample values for checks.
    pub fn values(self) -> &'static [(&'static str, &'static str)] {
        match self {
            ScopeKind::Day => &[
                ("day", "16"),
                ("month", "12"),
                ("weekday", "水"),
                ("holiday", "元日"),
                ("temps", "9°/2°"),
                ("weather", "晴れ 9° / 2°"),
            ],
            ScopeKind::Clock => &[
                ("yyyy", "2026"),
                ("yy", "26"),
                ("M", "12"),
                ("MM", "12"),
                ("d", "6"),
                ("dd", "06"),
                ("ddd", "日"),
                ("H", "9"),
                ("HH", "09"),
                ("h", "9"),
                ("hh", "09"),
                ("mm", "05"),
                ("ampm", "AM"),
            ],
            ScopeKind::System => &[("value", "42%"), ("label", "CPU")],
            ScopeKind::Battery => &[("value", "80%"), ("device", "keyboard")],
            ScopeKind::Sky => &[
                ("rain", "40%"),
                ("sunrise", "06:49"),
                ("sunset", "16:34"),
                ("moon-age", "18.1"),
                ("moon-name", "寝待月"),
            ],
            ScopeKind::News => &[("attribution", "Weather: Open-Meteo")],
        }
    }

    fn allows(self, element: &str) -> bool {
        match element {
            "events" => self == ScopeKind::Day,
            "headlines" => self == ScopeKind::News,
            "bar" => matches!(self, ScopeKind::System | ScopeKind::Battery),
            "moon" => self == ScopeKind::Sky,
            _ => true,
        }
    }
}

/// A palette color, optionally mixed from the background: "accent 12%".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub base: ColorBase,
    pub percent: Option<u8>,
}

impl Color {
    const fn of(base: ColorBase) -> Color {
        Color {
            base,
            percent: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorBase {
    Background,
    Panel,
    Accent,
    Text,
    Muted,
    Saturday,
    Holiday,
    Warning,
    Critical,
    /// Holiday color on Sundays and holidays, Saturday color on Saturdays,
    /// text color otherwise.
    DayColor,
    /// Critical, warning or accent by the item's thresholds.
    Level,
    Rgb([u8; 3]),
}

const NAMED_COLORS: [(&str, ColorBase); 11] = [
    ("background", ColorBase::Background),
    ("panel", ColorBase::Panel),
    ("accent", ColorBase::Accent),
    ("text", ColorBase::Text),
    ("muted", ColorBase::Muted),
    ("saturday", ColorBase::Saturday),
    ("holiday", ColorBase::Holiday),
    ("warning", ColorBase::Warning),
    ("critical", ColorBase::Critical),
    ("day-color", ColorBase::DayColor),
    ("level", ColorBase::Level),
];

const MAX_WEIGHT: u32 = 1_000;
const MAX_LENGTH: u32 = 2_000;
/// Long enough for a news heading with its stale note (40 + 40).
const MAX_TEXT_CHARS: usize = 100;

/// Attributes of each component when it contains its own elements.
pub(crate) fn component_attributes(element: &str) -> &'static [&'static str] {
    match element {
        "days" => &[
            "weight",
            "week",
            "day-offset",
            "day-count",
            "weights",
            "gap",
        ],
        "clock" => &["weight"],
        "system" => &[
            "weight",
            "items",
            "drives",
            "warning-at",
            "critical-at",
            "cpu-label",
            "memory-label",
            "disk-label",
            "uptime-label",
            "item-width",
            "gap",
        ],
        "battery" => &["weight", "warning-at", "critical-at", "item-width", "gap"],
        "sky" => &["weight", "rain-highlight-at", "moon-names"],
        "news" => &["weight"],
        _ => &[],
    }
}

/// Attributes each building block accepts. layouts/layout-v2.xsd declares
/// the same names; a test keeps the two in step.
pub(crate) fn allowed_attributes(element: &str) -> &'static [&'static str] {
    match element {
        "box" => &["weight", "if", "stroke", "fill", "border", "padding", "gap"],
        "when" => &["test", "stroke", "fill", "fade"],
        "row" | "column" => &["weight", "if", "gap", "align", "justify"],
        "text" => &[
            "weight",
            "if",
            "value",
            "size",
            "color",
            "align",
            "font",
            "font-weight",
        ],
        "digits" => &["weight", "if", "value", "size", "color", "align", "fit"],
        "icon" => &["weight", "if", "kind", "value", "size"],
        "bar" => &["weight", "if", "size", "length", "color", "track"],
        "line" => &["weight", "if", "size", "color"],
        "moon" => &["weight", "if", "size", "dark", "light"],
        "events" => &[
            "weight",
            "if",
            "max",
            "size",
            "line-gap",
            "color",
            "more",
            "more-color",
        ],
        "headlines" => &[
            "weight",
            "if",
            "max",
            "columns",
            "size",
            "line-gap",
            "column-gap",
            "color",
            "divider",
            "empty",
            "empty-color",
        ],
        "spacer" => &["weight", "if", "size"],
        "define" => &["name"],
        "use" => &["name"],
        _ => &[],
    }
}

/// Reads a component written with its own elements. `scope` carries the
/// component's settings, already read by the caller.
pub(super) fn convert_component(element: &XmlElement, scope: Scope) -> Result<Component, String> {
    let kind = scope.kind();
    let [body] = element.children.as_slice() else {
        return Err(element.at(&format!(
            "<{}> must contain exactly one element: what is drawn{}",
            kind.name(),
            match kind {
                ScopeKind::Day => " for each day",
                ScopeKind::System => " for each item",
                ScopeKind::Battery => " for each device",
                _ => "",
            }
        )));
    };
    Ok(Component {
        scope,
        body: convert_element(body, kind)?,
        xml: XmlCopy {
            attributes: copy(element)
                .attributes
                .into_iter()
                .filter(|(name, _)| name != "weight")
                .collect(),
            ..copy(element)
        },
    })
}

pub(super) fn days_settings(element: &XmlElement) -> Result<DaysSettings, String> {
    check_attributes(element, component_attributes("days"))?;
    let week = integer(element, "week", 0, 2)?.unwrap_or(0) as u8;
    let day_offset = integer(element, "day-offset", 0, 6)?.unwrap_or(0);
    let day_count = integer(element, "day-count", 1, 7)?.unwrap_or(7 - day_offset);
    if day_offset + day_count > 7 {
        return Err(element.at("day-offset + day-count must not exceed 7"));
    }
    let weights = match element.attributes.get("weights") {
        None => Vec::new(),
        Some(attribute) => {
            let weights = attribute
                .value
                .split_whitespace()
                .map(|word| {
                    word.parse::<u32>()
                        .ok()
                        .filter(|value| (1..=MAX_WEIGHT).contains(value))
                })
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| {
                    attribute.at(&format!(
                        "weights must be whole numbers from 1 to {MAX_WEIGHT}"
                    ))
                })?;
            if weights.len() != day_count as usize {
                return Err(attribute.at(&format!(
                    "weights lists {} value(s) for {day_count} day(s)",
                    weights.len()
                )));
            }
            weights
        }
    };
    Ok(DaysSettings {
        week,
        day_offset: day_offset as u8,
        day_count: day_count as u8,
        weights,
        gap: optional_length(element, "gap")?,
    })
}

/// A length, or a percentage up to the whole height.
fn item_width(value: &str) -> Result<Length, String> {
    match parse_length(value) {
        Ok(length) => Ok(length),
        Err(_) if !value.trim().starts_with("inner") => {
            let percent = parse_percent(value)?;
            if percent > 10_000 {
                return Err("must be between 0% and 100%".to_owned());
            }
            Ok(Length::Percent(percent))
        }
        Err(message) => Err(message),
    }
}

pub(super) fn repeat_settings(element: &XmlElement) -> Result<Repeat, String> {
    Ok(Repeat {
        item_width: match element.attributes.get("item-width") {
            None => None,
            Some(attribute) => Some(
                item_width(&attribute.value)
                    .map_err(|message| attribute.at(&format!("item-width: {message}")))?,
            ),
        },
        gap: optional_length(element, "gap")?.unwrap_or(Length::ZERO),
    })
}

/// Checks a component's attributes when it contains its own elements.
pub(super) fn check_component_attributes(element: &XmlElement) -> Result<(), String> {
    let allowed = component_attributes(&element.name);
    let short_form_only = super::source::allowed_attributes(&element.name);
    for (name, attribute) in &element.attributes {
        if !allowed.contains(&name.as_str()) && short_form_only.contains(&name.as_str()) {
            return Err(attribute.at(&format!(
                "{name} applies to <{}> written without child elements; \
                 with child elements, write sizes on the elements inside",
                element.name
            )));
        }
    }
    check_attributes(element, allowed)
}

fn convert_element(element: &XmlElement, scope: ScopeKind) -> Result<Element, String> {
    let name = element.name.as_str();
    check_attributes(element, allowed_attributes(name))?;
    if !scope.allows(name) {
        return Err(element.at(&format!(
            "<{name}> has nothing to show inside <{}>",
            scope.name()
        )));
    }
    let kind = match name {
        "box" => {
            let mut whens = Vec::new();
            let mut children = Vec::new();
            for child in &element.children {
                if child.name == "when" {
                    if !children.is_empty() {
                        return Err(child.at("<when> must come before the box's other elements"));
                    }
                    whens.push(convert_when(child, scope)?);
                } else {
                    children.push(convert_element(child, scope)?);
                }
            }
            ElementKind::Box(BoxElement {
                stroke: optional_color(element, "stroke")?,
                fill: optional_color(element, "fill")?,
                border: optional_length(element, "border")?,
                padding: optional_length(element, "padding")?.unwrap_or(Length::ZERO),
                gap: optional_length(element, "gap")?.unwrap_or(Length::ZERO),
                whens,
                children,
            })
        }
        "row" | "column" => ElementKind::Stack(StackElement {
            direction: if name == "row" {
                Direction::Row
            } else {
                Direction::Column
            },
            gap: optional_length(element, "gap")?.unwrap_or(Length::ZERO),
            align: align(element, "align")?,
            justify: align(element, "justify")?,
            children: children(element, scope)?,
        }),
        "text" => ElementKind::Text(TextElement {
            value: value(element, scope)?,
            size: size(element)?,
            color: color(element, "color", ColorBase::Text)?,
            align: align(element, "align")?,
            font: match element.attributes.get("font") {
                None => None,
                Some(attribute) => {
                    let face = attribute.value.trim();
                    if face.is_empty()
                        || face.chars().count() > 31
                        || face.chars().any(char::is_control)
                    {
                        return Err(
                            attribute.at("font must be a typeface name of 1 to 31 characters")
                        );
                    }
                    // Read once per process; the drawing code keeps the name.
                    Some(Box::leak(face.to_owned().into_boxed_str()))
                }
            },
            font_weight: integer(element, "font-weight", 100, 900)?.unwrap_or(400) as i32,
        }),
        "digits" => {
            let value = value(element, scope)?;
            // Inserted values are checked when drawn; fixed text here.
            if !value.contains('{') {
                if let Some(character) = value
                    .chars()
                    .find(|character| !crate::render::has_pixel_glyph(*character))
                {
                    return Err(element.at(&format!("<digits> cannot draw '{character}'")));
                }
            }
            ElementKind::Digits(DigitsElement {
                value,
                size: size(element)?,
                color: color(element, "color", ColorBase::Text)?,
                align: align(element, "align")?,
                shrink: match element.attributes.get("fit").map(|fit| fit.value.trim()) {
                    None | Some("shrink") => true,
                    Some("none") => false,
                    Some(other) => {
                        return Err(element
                            .at(&format!("digits fit must be shrink or none, not '{other}'")))
                    }
                },
            })
        }
        "icon" => ElementKind::Icon(IconElement {
            kind: match element.attributes.get("kind").map(|kind| kind.value.trim()) {
                None | Some("weather") => IconKind::Weather,
                Some("device") => IconKind::Device,
                Some(other) => {
                    return Err(element.at(&format!(
                        "icon kind must be weather or device, not '{other}'"
                    )))
                }
            },
            value: value(element, scope)?,
            size: size(element)?,
        }),
        "bar" => ElementKind::Bar(BarElement {
            size: size(element)?,
            length: optional_length(element, "length")?,
            color: color(element, "color", ColorBase::Level)?,
            track: color(element, "track", ColorBase::Panel)?,
        }),
        "line" => ElementKind::Line(LineElement {
            size: optional_length(element, "size")?,
            color: color(element, "color", ColorBase::Panel)?,
        }),
        "moon" => ElementKind::Moon(MoonElement {
            size: size(element)?,
            dark: optional_color(element, "dark")?,
            light: optional_color(element, "light")?,
        }),
        "events" => {
            let more = text(element, "more", "ほか{n}件")?;
            fill_template(&more, &[("n", "3")])
                .map_err(|message| element.at(&format!("more: {message}")))?;
            ElementKind::Events(EventsElement {
                max: integer(element, "max", 0, 1_000)?,
                size: size(element)?,
                line_gap: optional_length(element, "line-gap")?.unwrap_or(Length::Percent(37)),
                color: color(element, "color", ColorBase::Text)?,
                more,
                more_color: color(element, "more-color", ColorBase::Muted)?,
            })
        }
        "headlines" => ElementKind::Headlines(HeadlinesElement {
            max: integer(element, "max", 1, 1_000)?,
            columns: integer(element, "columns", 1, 4)?.unwrap_or(1) as u8,
            size: size(element)?,
            line_gap: optional_length(element, "line-gap")?.unwrap_or(Length::ZERO),
            column_gap: optional_length(element, "column-gap")?.unwrap_or(Length::ZERO),
            color: color(element, "color", ColorBase::Text)?,
            divider: optional_color(element, "divider")?,
            empty: text(element, "empty", "")?,
            empty_color: color(element, "empty-color", ColorBase::Muted)?,
        }),
        "spacer" => ElementKind::Spacer(match element.attributes.get("size") {
            Some(attribute) if attribute.value.trim().starts_with('-') => {
                match parse_length(&attribute.value.trim()[1..]) {
                    Ok(Length::Percent(percent)) => Some(Length::Back(percent)),
                    Ok(_) => return Err(attribute.at("size: only a percentage can be negative")),
                    Err(message) => return Err(attribute.at(&format!("size: {message}"))),
                }
            }
            _ => optional_length(element, "size")?,
        }),
        "when" => return Err(element.at("<when> belongs at the start of a <box>")),
        _ => {
            return Err(element.at(&format!(
                "unsupported element <{name}> inside <{}>",
                scope.name()
            )))
        }
    };
    if !matches!(kind, ElementKind::Box(_) | ElementKind::Stack(_)) && !element.children.is_empty()
    {
        return Err(element.at(&format!("<{name}> cannot contain child elements")));
    }
    Ok(Element {
        weight: integer(element, "weight", 1, MAX_WEIGHT)?,
        show_if: match element.attributes.get("if") {
            Some(attribute) => {
                conditions(&attribute.value, scope).map_err(|message| attribute.at(&message))?
            }
            None => Vec::new(),
        },
        kind,
    })
}

fn children(element: &XmlElement, scope: ScopeKind) -> Result<Vec<Element>, String> {
    if element.children.is_empty() {
        return Err(element.at(&format!(
            "<{}> must contain at least one element",
            element.name
        )));
    }
    element
        .children
        .iter()
        .map(|child| convert_element(child, scope))
        .collect()
}

fn convert_when(element: &XmlElement, scope: ScopeKind) -> Result<When, String> {
    check_attributes(element, allowed_attributes("when"))?;
    if !element.children.is_empty() {
        return Err(element.at("<when> cannot contain child elements"));
    }
    let test = element
        .attributes
        .get("test")
        .ok_or_else(|| element.at("<when> is missing required attribute 'test'"))?;
    let [condition] = conditions(&test.value, scope)
        .map_err(|message| test.at(&message))?
        .try_into()
        .map_err(|_| test.at("test names one condition"))?;
    Ok(When {
        test: condition,
        stroke: optional_color(element, "stroke")?,
        fill: optional_color(element, "fill")?,
        fade: integer(element, "fade", 0, 100)?.map(|value| value as u8),
    })
}

/// "today", "not-past", or several separated by spaces (any of them).
fn conditions(value: &str, scope: ScopeKind) -> Result<Vec<Condition>, String> {
    let known: Vec<&str> = TESTS
        .iter()
        .filter(|(_, test)| scope.tests().contains(test))
        .map(|(key, _)| *key)
        .collect();
    let list = value
        .split_whitespace()
        .map(|word| {
            let (negated, name) = match word.strip_prefix("not-") {
                Some(name) => (true, name),
                None => (false, word),
            };
            TESTS
                .iter()
                .find(|(key, test)| *key == name && scope.tests().contains(test))
                .map(|(_, test)| Condition {
                    negated,
                    test: *test,
                })
                .ok_or_else(|| {
                    if known.is_empty() {
                        format!("<{}> has no conditions", scope.name())
                    } else {
                        format!(
                            "unknown condition '{word}' in <{}>; use {} (or not-...)",
                            scope.name(),
                            known.join(" ")
                        )
                    }
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if list.is_empty() {
        return Err("name at least one condition".to_owned());
    }
    Ok(list)
}

fn check_attributes(element: &XmlElement, allowed: &[&str]) -> Result<(), String> {
    for (key, attribute) in &element.attributes {
        if !allowed.contains(&key.as_str()) {
            return Err(attribute.at(&format!("unknown attribute '{key}' on <{}>", element.name)));
        }
    }
    Ok(())
}

fn value(element: &XmlElement, scope: ScopeKind) -> Result<String, String> {
    let attribute = element.attributes.get("value").ok_or_else(|| {
        element.at(&format!(
            "<{}> is missing required attribute 'value'",
            element.name
        ))
    })?;
    let value = text(element, "value", "")?;
    fill_template(&value, scope.values()).map_err(|message| attribute.at(&message))?;
    Ok(value)
}

fn text(element: &XmlElement, name: &str, default: &str) -> Result<String, String> {
    let Some(attribute) = element.attributes.get(name) else {
        return Ok(default.to_owned());
    };
    if attribute.value.chars().count() > MAX_TEXT_CHARS
        || attribute.value.chars().any(char::is_control)
    {
        return Err(attribute.at(&format!(
            "{name} must be up to {MAX_TEXT_CHARS} printable characters"
        )));
    }
    Ok(attribute.value.clone())
}

fn size(element: &XmlElement) -> Result<u32, String> {
    let attribute = element.attributes.get("size").ok_or_else(|| {
        element.at(&format!(
            "<{}> is missing required attribute 'size'",
            element.name
        ))
    })?;
    let value = parse_percent(&attribute.value).map_err(|message| attribute.at(&message))?;
    if !(10..=MAX_LENGTH).contains(&value) {
        return Err(attribute.at("size must be between 0.10% and 20%"));
    }
    Ok(value)
}

/// "1.50%", "inner" or "inner*3".
fn optional_length(element: &XmlElement, name: &str) -> Result<Option<Length>, String> {
    let Some(attribute) = element.attributes.get(name) else {
        return Ok(None);
    };
    parse_length(&attribute.value)
        .map(Some)
        .map_err(|message| attribute.at(&format!("{name}: {message}")))
}

pub fn parse_length(value: &str) -> Result<Length, String> {
    let value = value.trim();
    if let Some(rest) = value.strip_prefix("inner") {
        let halves = match rest.strip_prefix('*') {
            None if rest.is_empty() => 2,
            None if rest == "/2" => 1,
            Some(number) => {
                number
                    .parse::<u8>()
                    .ok()
                    .filter(|times| (1..=10).contains(times))
                    .ok_or("write inner*N with N from 1 to 10")?
                    * 2
            }
            None => return Err("write inner, inner/2 or inner*N".to_owned()),
        };
        return Ok(Length::HalfInner(halves));
    }
    let percent = parse_percent(value)?;
    if percent > MAX_LENGTH {
        return Err(format!(
            "must be between 0% and {}",
            format_percent(MAX_LENGTH)
        ));
    }
    Ok(Length::Percent(percent))
}

fn integer(
    element: &XmlElement,
    name: &str,
    minimum: u32,
    maximum: u32,
) -> Result<Option<u32>, String> {
    let Some(attribute) = element.attributes.get(name) else {
        return Ok(None);
    };
    match attribute.value.trim().parse::<u32>() {
        Ok(value) if (minimum..=maximum).contains(&value) => Ok(Some(value)),
        _ => Err(attribute.at(&format!(
            "{name} must be an integer from {minimum} to {maximum}"
        ))),
    }
}

fn align(element: &XmlElement, name: &str) -> Result<Align, String> {
    let Some(attribute) = element.attributes.get(name) else {
        return Ok(Align::Start);
    };
    match attribute.value.trim() {
        "start" | "left" | "top" => Ok(Align::Start),
        "center" => Ok(Align::Center),
        "end" | "right" | "bottom" => Ok(Align::End),
        other => Err(attribute.at(&format!(
            "{name} must be start, center or end, not '{other}'"
        ))),
    }
}

fn color(element: &XmlElement, name: &str, default: ColorBase) -> Result<Color, String> {
    Ok(optional_color(element, name)?.unwrap_or(Color::of(default)))
}

/// "accent", "#3DFF7A", "day-color", or one of those and a percentage
/// mixed from the background: "accent 12%".
fn optional_color(element: &XmlElement, name: &str) -> Result<Option<Color>, String> {
    let Some(attribute) = element.attributes.get(name) else {
        return Ok(None);
    };
    parse_color_ref(&attribute.value)
        .map(Some)
        .map_err(|message| attribute.at(&format!("{name}: {message}")))
}

pub fn parse_color_ref(value: &str) -> Result<Color, String> {
    let mut words = value.split_whitespace();
    let base_word = words.next().ok_or("name a color")?;
    let base = match NAMED_COLORS.iter().find(|(key, _)| *key == base_word) {
        Some((_, base)) => *base,
        None => ColorBase::Rgb(parse_color(base_word).map_err(|_| {
            let names: Vec<&str> = NAMED_COLORS.iter().map(|(key, _)| *key).collect();
            format!(
                "'{base_word}' is neither #RRGGBB nor one of {}",
                names.join(" ")
            )
        })?),
    };
    let percent = match words.next() {
        None => None,
        Some(word) => {
            let value = word
                .strip_suffix('%')
                .and_then(|number| number.parse::<u8>().ok())
                .filter(|value| *value <= 100)
                .ok_or_else(|| format!("'{word}' must be a whole percentage from 0% to 100%"))?;
            Some(value)
        }
    };
    if words.next().is_some() {
        return Err("write a color and at most one percentage".to_owned());
    }
    Ok(Color { base, percent })
}

fn copy(element: &XmlElement) -> XmlCopy {
    XmlCopy {
        name: element.name.clone(),
        attributes: element
            .attributes
            .iter()
            .map(|(key, attribute)| (key.clone(), attribute.value.clone()))
            .collect(),
        children: element.children.iter().map(copy).collect(),
    }
}

#[cfg(test)]
mod tests {
    use crate::layout::source::parse_source;
    use crate::layout::template::Scope;
    use crate::layout::NodeKind;

    fn wallpaper(body: &str) -> String {
        format!(
            r##"<wallpaper version="2" background="#000000" panel="#111111" accent="#222222"
                text="#333333" muted="#444444">{body}</wallpaper>"##
        )
    }

    const CELL: &str =
        r#"<box stroke="panel" fill="background"><digits value="{day}" size="2%" /></box>"#;

    #[test]
    fn a_defined_cell_is_used_by_name() {
        let layout = parse_source(&wallpaper(&format!(
            r#"<define name="cell">{CELL}</define><days weights="1 1 1 1 1 2 2"><use name="cell" /></days>"#
        )))
        .unwrap();
        let NodeKind::Component(component) = &layout.root.children[0].kind else {
            panic!("expected a component");
        };
        let Scope::Days(days) = &component.scope else {
            panic!("expected <days>");
        };
        assert_eq!(days.weights, [1, 1, 1, 1, 1, 2, 2]);
        assert_eq!(component.xml.children[0].name, "box");
    }

    #[test]
    fn every_component_takes_elements() {
        let layout = parse_source(&wallpaper(
            r#"<system items="cpu uptime" item-width="inner*8" gap="inner/2">
                 <column><digits value="{value}" size="2%" fit="none" /><bar size="0.4%" if="gauge" /></column>
               </system>
               <battery><column><icon kind="device" value="{device}" size="3%" /><digits value="{value}" size="1%" color="level" /></column></battery>
               <clock><box><text value="{M}/{d}" size="2%" /><spacer size="-0.5%" /><text value="{ddd} {h}:{mm} {ampm}" size="3%" font="Segoe UI" font-weight="300" /></box></clock>
               <sky moon-names="a,b,c,d,e,f,g,h,i"><row><text value="{moon-name}" size="1%" /><moon size="2%" /><line /></row></sky>
               <news><headlines size="1%" columns="3" divider="panel" /></news>"#,
        ))
        .unwrap();
        let scopes: Vec<&str> = layout
            .root
            .children
            .iter()
            .map(|node| match &node.kind {
                NodeKind::Component(component) => match component.scope {
                    Scope::System(_) => "system",
                    Scope::Battery(_) => "battery",
                    Scope::Clock => "clock",
                    Scope::Sky(_) => "sky",
                    Scope::News => "news",
                    Scope::Days(_) => "days",
                },
                _ => "other",
            })
            .collect();
        assert_eq!(scopes, ["system", "battery", "clock", "sky", "news"]);
        let NodeKind::Component(system) = &layout.root.children[0].kind else {
            unreachable!()
        };
        let Scope::System(settings) = &system.scope else {
            unreachable!()
        };
        assert_eq!(settings.repeat.gap, super::Length::HalfInner(1));
        assert_eq!(
            settings.repeat.item_width,
            Some(super::Length::HalfInner(16))
        );
        assert_eq!(
            parse_source(&crate::layout::source::to_xml(&layout)).unwrap(),
            layout
        );
    }

    #[test]
    fn mistakes_are_reported_with_their_place() {
        for (body, message) in [
            (
                format!(r#"<days weights="1 2">{CELL}</days>"#),
                "weights lists 2 value(s) for 7 day(s)",
            ),
            (
                format!(r#"<days day-offset="5" day-count="3">{CELL}</days>"#),
                "must not exceed 7",
            ),
            (
                "<days><use name=\"nothing\" /></days>".to_owned(),
                "nothing is defined as 'nothing'",
            ),
            (
                r#"<define name="a"><box><use name="a" /></box></define><days><use name="a" /></days>"#
                    .to_owned(),
                "a definition may be using itself",
            ),
            (
                r#"<days><box><text value="x" size="1%" if="tomorrow" /></box></days>"#.to_owned(),
                "unknown condition 'tomorrow'",
            ),
            (
                r#"<days><box><text value="{dayy}" size="1%" /></box></days>"#.to_owned(),
                "uses {dayy}",
            ),
            (
                r#"<days><box fill="accent 120%"><spacer /></box></days>"#.to_owned(),
                "from 0% to 100%",
            ),
            (
                r#"<days><box><digits value="あ" size="1%" /></box></days>"#.to_owned(),
                "cannot draw 'あ'",
            ),
            (
                r#"<days><box><spacer /><when test="today" /></box></days>"#.to_owned(),
                "must come before",
            ),
            (format!(r#"<days>{CELL}{CELL}</days>"#), "exactly one element"),
            (
                r#"<clock><text value="{day}" size="1%" /></clock>"#.to_owned(),
                "uses {day}",
            ),
            (
                r#"<sky><box><text value="x" size="1%" if="today" /></box></sky>"#.to_owned(),
                "unknown condition 'today' in <sky>",
            ),
            (
                r#"<news><box><events size="1%" /></box></news>"#.to_owned(),
                "<events> has nothing to show inside <news>",
            ),
            (
                r#"<system><box gap="inner*20"><spacer /></box></system>"#.to_owned(),
                "inner*N with N from 1 to 10",
            ),
            (
                r#"<clock font-size="2%"><spacer /></clock>"#.to_owned(),
                "unknown attribute 'font-size' on <clock>",
            ),
            (
                r#"<news title="N"><spacer /></news>"#.to_owned(),
                "title applies to <news> written without child elements",
            ),
            (
                r#"<clock><bar size="1%" /></clock>"#.to_owned(),
                "<bar> has nothing to show inside <clock>",
            ),
            (
                r#"<battery><moon size="1%" /></battery>"#.to_owned(),
                "<moon> has nothing to show inside <battery>",
            ),
            (
                r#"<sky><headlines size="1%" /></sky>"#.to_owned(),
                "<headlines> has nothing to show inside <sky>",
            ),
            (
                r#"<system><digits value="{value}" size="1%" fit="squeeze" /></system>"#.to_owned(),
                "fit must be shrink or none",
            ),
            (
                r#"<battery><icon kind="pet" value="{device}" size="1%" /></battery>"#.to_owned(),
                "kind must be weather or device",
            ),
            (
                r#"<clock><box><spacer size="-inner" /></box></clock>"#.to_owned(),
                "only a percentage can be negative",
            ),
            (
                r#"<system><spacer size="inner/3" /></system>"#.to_owned(),
                "inner, inner/2 or inner*N",
            ),
            (
                r#"<battery warning-at="10" critical-at="30"><spacer /></battery>"#.to_owned(),
                "critical-at must not be above warning-at",
            ),
        ] {
            let error = parse_source(&wallpaper(&body)).expect_err(message);
            assert!(error.contains(message), "{message}: {error}");
            assert!(
                error.starts_with(|c: char| c.is_ascii_digit()),
                "no position: {error}"
            );
        }
    }
}
