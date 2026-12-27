//! Components whose inside is written in the layout XML.
//!
//! A component such as `<days>` supplies data (a date, its holiday, events,
//! weather); what is drawn and where comes from a small tree of building
//! blocks: `box`, `row`, `column`, `text`, `digits`, `icon`, `events` and
//! `spacer`. Values are inserted with `{name}`, and `if` / `<when>` switch on
//! a fixed set of conditions such as `today` or `holiday`.

use super::source::XmlElement;
use super::{fill_template, format_percent, parse_color, parse_percent, Direction};

/// Days of one calendar week, each drawn from the same cell template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaysLayout {
    /// 0 = this week, 1 = next, 2 = the week after.
    pub week: u8,
    pub day_offset: u8,
    pub day_count: u8,
    /// Width ratio of each shown day, in display order. Empty: equal.
    pub weights: Vec<u32>,
    /// Space between cells; `None` keeps the built-in spacing.
    pub gap: Option<u32>,
    pub cell: Element,
    /// The element as read (after `<use>` is expanded), written back by
    /// compile-layout.
    pub xml: XmlCopy,
}

/// A plain copy of an XML element, attributes sorted by name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlCopy {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<XmlCopy>,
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
    Events(EventsElement),
    /// Empty space of a fixed size, or of its weight.
    Spacer(Option<u32>),
}

/// An outlined, filled area whose children are stacked top to bottom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoxElement {
    pub stroke: Option<Color>,
    pub fill: Option<Color>,
    /// Outline width; `None` uses the panels' width.
    pub border: Option<u32>,
    pub padding: Padding,
    pub gap: u32,
    pub whens: Vec<When>,
    pub children: Vec<Element>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Padding {
    /// The layout's inner-padding.
    Inner,
    Length(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackElement {
    pub direction: Direction,
    pub gap: u32,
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
}

/// The 5x7 bitmap characters of the clock and dates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigitsElement {
    pub value: String,
    /// Height of the characters.
    pub size: u32,
    pub color: Color,
    pub align: Align,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconElement {
    /// A weather description such as "晴れ 9° / 2°".
    pub value: String,
    pub size: u32,
}

/// The day's events, one per line, with a "more" line when not all fit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventsElement {
    /// Most events shown; `None` shows as many as fit.
    pub max: Option<u32>,
    pub size: u32,
    pub line_gap: u32,
    pub color: Color,
    pub more: String,
    pub more_color: Color,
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
}

pub const TESTS: [(&str, Test); 10] = [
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
];

/// Values `{name}` may insert in a day cell, with sample values for checks.
pub const DAY_VALUES: [(&str, &str); 6] = [
    ("day", "16"),
    ("month", "12"),
    ("weekday", "水"),
    ("holiday", "元日"),
    ("temps", "9°/2°"),
    ("weather", "晴れ 9° / 2°"),
];

/// A palette color, optionally mixed from the background: "accent 12%".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub base: ColorBase,
    pub percent: Option<u8>,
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
    Rgb([u8; 3]),
}

const NAMED_COLORS: [(&str, ColorBase); 10] = [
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
];

const MAX_WEIGHT: u32 = 1_000;
const MAX_LENGTH: u32 = 2_000;
const MAX_TEXT_CHARS: usize = 40;

/// Attributes each building block accepts. layouts/layout-v2.xsd declares
/// the same names; a test keeps the two in step.
pub(crate) fn allowed_attributes(element: &str) -> &'static [&'static str] {
    match element {
        "days" => &[
            "weight",
            "week",
            "day-offset",
            "day-count",
            "weights",
            "gap",
        ],
        "box" => &["weight", "if", "stroke", "fill", "border", "padding", "gap"],
        "when" => &["test", "stroke", "fill", "fade"],
        "row" | "column" => &["weight", "if", "gap", "align", "justify"],
        "text" => &["weight", "if", "value", "size", "color", "align"],
        "digits" => &["weight", "if", "value", "size", "color", "align"],
        "icon" => &["weight", "if", "value", "size"],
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
        "spacer" => &["weight", "if", "size"],
        "define" => &["name"],
        "use" => &["name"],
        _ => &[],
    }
}

pub(super) fn convert_days(element: &XmlElement) -> Result<DaysLayout, String> {
    check_attributes(element, "days")?;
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
    let gap = match element.attributes.get("gap") {
        Some(_) => Some(length(element, "gap")?),
        None => None,
    };
    let [cell] = element.children.as_slice() else {
        return Err(
            element.at("<days> must contain exactly one element: the cell drawn for each day")
        );
    };
    Ok(DaysLayout {
        week,
        day_offset: day_offset as u8,
        day_count: day_count as u8,
        weights,
        gap,
        cell: convert_element(cell)?,
        // The weight lives in the layout node.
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

fn convert_element(element: &XmlElement) -> Result<Element, String> {
    let name = element.name.as_str();
    check_attributes(element, name)?;
    let kind = match name {
        "box" => {
            let mut whens = Vec::new();
            let mut children = Vec::new();
            for child in &element.children {
                if child.name == "when" {
                    if !children.is_empty() {
                        return Err(child.at("<when> must come before the box's other elements"));
                    }
                    whens.push(convert_when(child)?);
                } else {
                    children.push(convert_element(child)?);
                }
            }
            ElementKind::Box(BoxElement {
                stroke: optional_color(element, "stroke")?,
                fill: optional_color(element, "fill")?,
                border: match element.attributes.get("border") {
                    Some(_) => Some(length(element, "border")?),
                    None => None,
                },
                padding: match element.attributes.get("padding") {
                    Some(attribute) if attribute.value.trim() == "inner" => Padding::Inner,
                    Some(_) => Padding::Length(length(element, "padding")?),
                    None => Padding::Length(0),
                },
                gap: length(element, "gap")?,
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
            gap: length(element, "gap")?,
            align: align(element, "align")?,
            justify: align(element, "justify")?,
            children: children(element)?,
        }),
        "text" => ElementKind::Text(TextElement {
            value: value(element)?,
            size: size(element)?,
            color: color(element, "color", ColorBase::Text)?,
            align: align(element, "align")?,
        }),
        "digits" => {
            let value = value(element)?;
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
            })
        }
        "icon" => ElementKind::Icon(IconElement {
            value: value(element)?,
            size: size(element)?,
        }),
        "events" => {
            let more = text(element, "more", "ほか{n}件")?;
            fill_template(&more, &[("n", "3")])
                .map_err(|message| element.at(&format!("more: {message}")))?;
            ElementKind::Events(EventsElement {
                max: integer(element, "max", 0, 1_000)?,
                size: size(element)?,
                line_gap: match element.attributes.get("line-gap") {
                    Some(_) => length(element, "line-gap")?,
                    None => 37,
                },
                color: color(element, "color", ColorBase::Text)?,
                more,
                more_color: color(element, "more-color", ColorBase::Muted)?,
            })
        }
        "spacer" => ElementKind::Spacer(match element.attributes.get("size") {
            Some(_) => Some(length(element, "size")?),
            None => None,
        }),
        "when" => return Err(element.at("<when> belongs at the start of a <box>")),
        _ => return Err(element.at(&format!("unsupported element <{name}> inside a cell"))),
    };
    if !matches!(kind, ElementKind::Box(_) | ElementKind::Stack(_)) && !element.children.is_empty()
    {
        return Err(element.at(&format!("<{name}> cannot contain child elements")));
    }
    Ok(Element {
        weight: integer(element, "weight", 1, MAX_WEIGHT)?,
        show_if: match element.attributes.get("if") {
            Some(attribute) => {
                conditions(&attribute.value).map_err(|message| attribute.at(&message))?
            }
            None => Vec::new(),
        },
        kind,
    })
}

fn children(element: &XmlElement) -> Result<Vec<Element>, String> {
    if element.children.is_empty() {
        return Err(element.at(&format!(
            "<{}> must contain at least one element",
            element.name
        )));
    }
    element.children.iter().map(convert_element).collect()
}

fn convert_when(element: &XmlElement) -> Result<When, String> {
    check_attributes(element, "when")?;
    if !element.children.is_empty() {
        return Err(element.at("<when> cannot contain child elements"));
    }
    let test = element
        .attributes
        .get("test")
        .ok_or_else(|| element.at("<when> is missing required attribute 'test'"))?;
    let [condition] = conditions(&test.value)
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
fn conditions(value: &str) -> Result<Vec<Condition>, String> {
    let list = value
        .split_whitespace()
        .map(|word| {
            let (negated, name) = match word.strip_prefix("not-") {
                Some(name) => (true, name),
                None => (false, word),
            };
            TESTS
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, test)| Condition {
                    negated,
                    test: *test,
                })
                .ok_or_else(|| {
                    let names: Vec<&str> = TESTS.iter().map(|(key, _)| *key).collect();
                    format!(
                        "unknown condition '{word}'; use {} (or not-...)",
                        names.join(" ")
                    )
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    if list.is_empty() {
        return Err("name at least one condition".to_owned());
    }
    Ok(list)
}

fn check_attributes(element: &XmlElement, name: &str) -> Result<(), String> {
    let allowed = allowed_attributes(name);
    for (key, attribute) in &element.attributes {
        if !allowed.contains(&key.as_str()) {
            return Err(attribute.at(&format!("unknown attribute '{key}' on <{name}>")));
        }
    }
    Ok(())
}

fn value(element: &XmlElement) -> Result<String, String> {
    let attribute = element.attributes.get("value").ok_or_else(|| {
        element.at(&format!(
            "<{}> is missing required attribute 'value'",
            element.name
        ))
    })?;
    let value = text(element, "value", "")?;
    fill_template(&value, &DAY_VALUES).map_err(|message| attribute.at(&message))?;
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
    if !(25..=MAX_LENGTH).contains(&value) {
        return Err(attribute.at("size must be between 0.25% and 20%"));
    }
    Ok(value)
}

fn length(element: &XmlElement, name: &str) -> Result<u32, String> {
    let Some(attribute) = element.attributes.get(name) else {
        return Ok(0);
    };
    let value = parse_percent(&attribute.value).map_err(|message| attribute.at(&message))?;
    if value > MAX_LENGTH {
        return Err(attribute.at(&format!(
            "{name} must be between 0% and {}",
            format_percent(MAX_LENGTH)
        )));
    }
    Ok(value)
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
    Ok(optional_color(element, name)?.unwrap_or(Color {
        base: default,
        percent: None,
    }))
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
        let NodeKind::Days(days) = &layout.root.children[0].kind else {
            panic!("expected <days>");
        };
        assert_eq!(days.weights, [1, 1, 1, 1, 1, 2, 2]);
        assert_eq!(days.xml.children[0].name, "box");
    }

    #[test]
    fn mistakes_are_reported_with_their_place() {
        for (body, message) in [
            (format!(r#"<days weights="1 2">{CELL}</days>"#), "weights lists 2 value(s) for 7 day(s)"),
            (format!(r#"<days day-offset="5" day-count="3">{CELL}</days>"#), "must not exceed 7"),
            ("<days><use name=\"nothing\" /></days>".to_owned(), "nothing is defined as 'nothing'"),
            (
                r#"<define name="a"><box><use name="a" /></box></define><days><use name="a" /></days>"#.to_owned(),
                "a definition may be using itself",
            ),
            (r#"<days><box><text value="x" size="1%" if="tomorrow" /></box></days>"#.to_owned(), "unknown condition 'tomorrow'"),
            (r#"<days><box><text value="{dayy}" size="1%" /></box></days>"#.to_owned(), "uses {dayy}"),
            (r#"<days><box fill="accent 120%"><spacer /></box></days>"#.to_owned(), "from 0% to 100%"),
            (r#"<days><box><digits value="あ" size="1%" /></box></days>"#.to_owned(), "cannot draw 'あ'"),
            (r#"<days><box><spacer /><when test="today" /></box></days>"#.to_owned(), "must come before"),
            (format!(r#"<days>{CELL}{CELL}</days>"#), "exactly one element"),
        ] {
            let error = parse_source(&wallpaper(&body)).expect_err(message);
            assert!(error.contains(message), "{message}: {error}");
            assert!(error.starts_with(|c: char| c.is_ascii_digit()), "no position: {error}");
        }
    }
}
