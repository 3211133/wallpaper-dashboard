//! Reads the editable layout XML (version 2): nested `<row>` / `<column>`
//! containers whose children share space by `weight`.

use crate::clock::LocalDateTime;
use crate::data::{MAX_EVENTS_PER_DAY, MAX_NEWS_ITEMS};
use crate::layout::template::{
    self, BatterySettings, Component, Scope, SkySettings, SystemSettings,
};
use crate::layout::{
    color_string, fill_template, format_percent, legacy, parse_color, parse_percent, BatteryLayout,
    ClockLayout, ClockStyle, Direction, IconColors, Layout, NewsLayout, Node, NodeKind, SkyLayout,
    Stack, SystemItem, SystemLayout, WeekLayout, WeekStart, DEFAULT_MOON_NAMES, MOON_PHASES,
};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

type AppResult<T> = Result<T, Box<dyn Error>>;
const MAX_SOURCE_BYTES: u64 = 262_144;
const SOURCE_VERSION: &str = "2";
const MAX_DEPTH: usize = 16;
const MAX_ELEMENTS: usize = 512;
/// Elements after every <use> is replaced by its <define>.
const MAX_EXPANDED_ELEMENTS: usize = 4_096;
const MAX_WEIGHT: u32 = 1_000;
const MAX_LENGTH: u32 = 2_000;
const DEFAULT_SATURDAY: [u8; 3] = [120, 170, 245];
const DEFAULT_HOLIDAY: [u8; 3] = [240, 120, 120];
const DEFAULT_WARNING: [u8; 3] = [240, 177, 70];
const DEFAULT_CRITICAL: [u8; 3] = [232, 91, 91];
const DEFAULT_FONT: &str = "DotGothic16";
/// Longest label, title or message a layout may set.
const MAX_TEXT_CHARS: usize = 40;
/// Reference size used by compile-layout to catch layouts that cannot fit.
const CHECK_WIDTH: u32 = 1_920;
const CHECK_HEIGHT: u32 = 1_080;

pub fn compile_file(source_path: &Path, output_path: &Path) -> AppResult<()> {
    let layout = read_file(source_path)?;
    layout
        .resolve(CHECK_WIDTH, CHECK_HEIGHT)
        .map_err(|message| format!("{}: {message}", source_path.display()))?;
    // Components given by attributes only are written out in full; the
    // result must still be within what a layout may hold.
    parse_source(&to_xml(&layout)).map_err(|message| {
        format!(
            "{}: written out in full, the layout is too large ({message}); \
             use fewer or less deeply nested components",
            source_path.display()
        )
    })?;
    crate::layout::compiled::write_file(output_path, &layout)?;
    Ok(())
}

/// Reads and validates a layout XML file (the source or its compiled copy).
pub fn read_file(path: &Path) -> AppResult<Layout> {
    Ok(read_file_with_content(path)?.0)
}

pub(crate) fn read_file_with_content(path: &Path) -> AppResult<(Layout, String)> {
    let metadata =
        fs::metadata(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    if metadata.len() > MAX_SOURCE_BYTES {
        return Err(format!(
            "{} exceeds the {} byte layout limit",
            path.display(),
            MAX_SOURCE_BYTES
        )
        .into());
    }
    let content = fs::read_to_string(path)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let layout = parse_source(content.trim_start_matches('\u{feff}'))
        .map_err(|message| format!("{}: {message}", path.display()))?;
    Ok((layout, content))
}

pub(crate) fn parse_source(source: &str) -> Result<Layout, String> {
    let mut parser = XmlParser::new(source);
    parser.skip_misc()?;
    if parser.is_eof() {
        return Err(parser.failure("expected <wallpaper> root element"));
    }
    let mut element_count = 0;
    let mut root = parse_element(&mut parser, 0, &mut element_count)?;
    parser.skip_misc()?;
    if !parser.is_eof() {
        return Err(parser.failure("content after </wallpaper> is not supported"));
    }
    if root.name != "wallpaper" {
        return Err(at(
            root.line,
            root.column,
            "expected <wallpaper> root element",
        ));
    }
    reject_unknown_attributes(&root, allowed_attributes("wallpaper"))?;
    expand_definitions(&mut root)?;
    let version = required(&root, "version")?;
    if version.value == "1" {
        return Err(at(
            version.line,
            version.column,
            "version 1 (fixed x/y/width/height slots) is no longer supported; \
             rewrite it with <row>/<column> and weight (see the layout-source-v2 page in the wiki)",
        ));
    }
    if version.value != SOURCE_VERSION {
        return Err(at(
            version.line,
            version.column,
            &format!("version must be '{SOURCE_VERSION}'"),
        ));
    }

    Ok(Layout {
        background: color_attribute(&root, "background")?,
        panel: color_attribute(&root, "panel")?,
        accent: color_attribute(&root, "accent")?,
        text: color_attribute(&root, "text")?,
        muted: color_attribute(&root, "muted")?,
        saturday: optional_color_attribute(&root, "saturday", DEFAULT_SATURDAY)?,
        holiday: optional_color_attribute(&root, "holiday", DEFAULT_HOLIDAY)?,
        warning: optional_color_attribute(&root, "warning", DEFAULT_WARNING)?,
        critical: optional_color_attribute(&root, "critical", DEFAULT_CRITICAL)?,
        font: font_face_attribute(&root)?,
        inner_padding: match root.attributes.get("inner-padding") {
            Some(_) => Some(length_attribute(&root, "inner-padding")?),
            None => None,
        },
        week_start: match choice_attribute(&root, "week-start", &["sunday", "monday"])? {
            Some("monday") => WeekStart::Monday,
            _ => WeekStart::Sunday,
        },
        icons: {
            let default = IconColors::default();
            IconColors {
                sun: optional_color_attribute(&root, "icon-sun", default.sun)?,
                cloud: optional_color_attribute(&root, "icon-cloud", default.cloud)?,
                dark_cloud: optional_color_attribute(&root, "icon-dark-cloud", default.dark_cloud)?,
                rain: optional_color_attribute(&root, "icon-rain", default.rain)?,
                snow: optional_color_attribute(&root, "icon-snow", default.snow)?,
                fog: optional_color_attribute(&root, "icon-fog", default.fog)?,
                moon: optional_color_attribute(&root, "icon-moon", default.moon)?,
            }
        },
        root: Stack {
            direction: Direction::Column,
            gap: length_attribute(&root, "gap")?,
            padding: length_attribute(&root, "padding")?,
            children: convert_children(&root)?,
        },
    })
}

fn parse_element(
    parser: &mut XmlParser,
    depth: usize,
    element_count: &mut usize,
) -> Result<XmlElement, String> {
    let mut element = parser.parse_start_tag()?;
    *element_count += 1;
    if *element_count > MAX_ELEMENTS {
        return Err(at(
            element.line,
            element.column,
            &format!("a layout may contain at most {MAX_ELEMENTS} elements"),
        ));
    }
    if depth > MAX_DEPTH {
        return Err(at(
            element.line,
            element.column,
            &format!("elements may be nested at most {MAX_DEPTH} levels deep"),
        ));
    }
    if element.self_closing {
        return Ok(element);
    }
    loop {
        parser.skip_misc()?;
        if parser.starts_with("</") {
            let (name, line, column) = parser.parse_end_tag()?;
            if name != element.name {
                return Err(at(
                    line,
                    column,
                    &format!("expected </{}>, found </{name}>", element.name),
                ));
            }
            return Ok(element);
        }
        if parser.is_eof() {
            return Err(parser.failure(&format!("missing </{}>", element.name)));
        }
        if parser.peek() != Some('<') {
            return Err(parser.failure("text nodes are not supported"));
        }
        element
            .children
            .push(parse_element(parser, depth + 1, element_count)?);
    }
}

/// Takes the `<define name="...">` children of `<wallpaper>` out and
/// replaces every `<use name="..."/>` with a copy of the defined element.
fn expand_definitions(root: &mut XmlElement) -> Result<(), String> {
    let mut definitions: BTreeMap<String, XmlElement> = BTreeMap::new();
    let mut kept = Vec::new();
    for child in std::mem::take(&mut root.children) {
        if child.name != "define" {
            kept.push(child);
            continue;
        }
        reject_unknown_attributes(
            &child,
            crate::layout::template::allowed_attributes("define"),
        )?;
        let name = required(&child, "name")?.value.trim().to_owned();
        if name.is_empty() {
            return Err(child.at("define name must not be empty"));
        }
        let [body] = <[XmlElement; 1]>::try_from(child.children.clone())
            .map_err(|_| child.at("<define> must contain exactly one element"))?;
        if definitions.insert(name.clone(), body).is_some() {
            return Err(child.at(&format!("'{name}' is defined twice")));
        }
    }
    root.children = kept;
    let mut count = 0;
    for child in &mut root.children {
        expand_uses(child, &definitions, 0, &mut count)?;
    }
    Ok(())
}

fn expand_uses(
    element: &mut XmlElement,
    definitions: &BTreeMap<String, XmlElement>,
    depth: usize,
    count: &mut usize,
) -> Result<(), String> {
    *count += 1;
    if *count > MAX_EXPANDED_ELEMENTS || depth > MAX_DEPTH * 2 {
        return Err(element.at(&format!(
            "with every <use> expanded the layout exceeds {MAX_EXPANDED_ELEMENTS} elements \
             or {} levels (a definition may be using itself)",
            MAX_DEPTH * 2
        )));
    }
    if element.name == "define" {
        return Err(element.at("<define> belongs directly inside <wallpaper>"));
    }
    if element.name == "use" {
        reject_unknown_attributes(element, crate::layout::template::allowed_attributes("use"))?;
        if !element.children.is_empty() {
            return Err(element.at("<use> cannot contain child elements"));
        }
        let name = required(element, "name")?.value.trim().to_owned();
        let body = definitions
            .get(&name)
            .ok_or_else(|| element.at(&format!("nothing is defined as '{name}'")))?;
        *element = body.clone();
    }
    for child in &mut element.children {
        expand_uses(child, definitions, depth + 1, count)?;
    }
    Ok(())
}

fn convert_children(element: &XmlElement) -> Result<Vec<Node>, String> {
    if element.children.is_empty() {
        return Err(at(
            element.line,
            element.column,
            &format!("<{}> must contain at least one element", element.name),
        ));
    }
    element.children.iter().map(convert_node).collect()
}

fn convert_node(element: &XmlElement) -> Result<Node, String> {
    let name = element.name.as_str();
    let kind = match name {
        "row" | "column" => {
            reject_unknown_attributes(element, allowed_attributes(name))?;
            NodeKind::Stack(Stack {
                direction: if name == "row" {
                    Direction::Row
                } else {
                    Direction::Column
                },
                gap: length_attribute(element, "gap")?,
                padding: length_attribute(element, "padding")?,
                children: convert_children(element)?,
            })
        }
        "spacer" => {
            reject_unknown_attributes(element, allowed_attributes(name))?;
            if !element.children.is_empty() {
                return Err(element.at("<spacer> cannot contain child elements"));
            }
            NodeKind::Spacer
        }
        "days" | "week" | "clock" | "system" | "battery" | "sky" | "news" => {
            NodeKind::Component(Box::new(convert_component(element)?))
        }
        _ => {
            return Err(at(
                element.line,
                element.column,
                &format!("unsupported element <{name}>"),
            ))
        }
    };
    Ok(Node {
        weight: integer_attribute(element, "weight", 1, MAX_WEIGHT)?.unwrap_or(1),
        kind,
    })
}

/// A component written with its own elements, or its short form (no
/// child elements) written out first.
fn convert_component(element: &XmlElement) -> Result<Component, String> {
    let name = element.name.as_str();
    if element.children.is_empty() && name != "days" {
        let written = short_form(element)?.written_out();
        let mut parser = XmlParser::new(&written);
        let mut count = 0;
        let expanded = parse_element(&mut parser, 0, &mut count)
            .and_then(|written| convert_component(&written))
            .map_err(|message| {
                element.at(&format!(
                    "cannot write out <{name}> ({message}); please report this"
                ))
            })?;
        return Ok(expanded);
    }
    let scope = match name {
        "days" => Scope::Days(template::days_settings(element)?),
        "week" => {
            return Err(
                element.at("<week> takes no child elements; write the cell inside <days> instead")
            )
        }
        "clock" => {
            template::check_component_attributes(element)?;
            Scope::Clock
        }
        "system" => {
            template::check_component_attributes(element)?;
            let (warning_at, critical_at) = thresholds(element, 75, 90, true)?;
            Scope::System(SystemSettings {
                items: system_items(element)?,
                drives: drives_attribute(element)?,
                warning_at,
                critical_at,
                cpu_label: text_attribute(element, "cpu-label", "CPU")?,
                memory_label: text_attribute(element, "memory-label", "メモリ")?,
                disk_label: template_attribute(
                    element,
                    "disk-label",
                    "{drive}: 空き",
                    &[("drive", "C")],
                )?,
                uptime_label: text_attribute(element, "uptime-label", "起動から")?,
                repeat: template::repeat_settings(element)?,
            })
        }
        "battery" => {
            template::check_component_attributes(element)?;
            let (warning_at, critical_at) = thresholds(element, 50, 20, false)?;
            Scope::Battery(BatterySettings {
                warning_at,
                critical_at,
                repeat: template::repeat_settings(element)?,
            })
        }
        "sky" => {
            template::check_component_attributes(element)?;
            Scope::Sky(SkySettings {
                rain_highlight_at: integer_attribute(element, "rain-highlight-at", 0, 101)?
                    .unwrap_or(50) as u8,
                moon_names: moon_names_attribute(element)?,
            })
        }
        _ => {
            template::check_component_attributes(element)?;
            Scope::News
        }
    };
    template::convert_component(element, scope)
}

/// warning-at and critical-at: for load, critical is the higher; for
/// charge, the lower.
fn thresholds(
    element: &XmlElement,
    default_warning: u32,
    default_critical: u32,
    rising: bool,
) -> Result<(u8, u8), String> {
    let low = if rising { 1 } else { 0 };
    let warning = integer_attribute(element, "warning-at", low, 100)?.unwrap_or(default_warning);
    let critical = integer_attribute(element, "critical-at", low, 100)?.unwrap_or(default_critical);
    if rising && warning > critical {
        return Err(element.at(&format!(
            "<{}> warning-at must not be above critical-at",
            element.name
        )));
    }
    if !rising && critical > warning {
        return Err(element.at(&format!(
            "<{}> critical-at must not be above warning-at",
            element.name
        )));
    }
    Ok((warning as u8, critical as u8))
}

/// A component given by attributes only, as read.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ShortForm {
    Battery(BatteryLayout),
    Clock(ClockLayout),
    News(NewsLayout),
    Sky(SkyLayout),
    System(SystemLayout),
    Week(WeekLayout),
}

impl ShortForm {
    /// The elements it stands for.
    fn written_out(&self) -> String {
        match self {
            ShortForm::Battery(battery) => legacy::battery(battery),
            ShortForm::Clock(clock) => legacy::clock(clock),
            ShortForm::News(news) => legacy::news(news),
            ShortForm::Sky(sky) => legacy::sky(sky),
            ShortForm::System(system) => legacy::system(system),
            ShortForm::Week(week) => legacy::week(week),
        }
    }
}

/// Every component of a layout given by attributes only, as read.
#[cfg(test)]
pub(crate) fn short_forms(source: &str) -> Result<Vec<ShortForm>, String> {
    fn walk(element: &XmlElement, found: &mut Vec<ShortForm>) -> Result<(), String> {
        let component = matches!(
            element.name.as_str(),
            "week" | "clock" | "system" | "battery" | "sky" | "news"
        );
        if component && element.children.is_empty() {
            found.push(short_form(element)?);
        }
        if !component {
            for child in &element.children {
                walk(child, found)?;
            }
        }
        Ok(())
    }
    let mut parser = XmlParser::new(source);
    parser.skip_misc()?;
    let mut count = 0;
    let mut root = parse_element(&mut parser, 0, &mut count)?;
    expand_definitions(&mut root)?;
    let mut found = Vec::new();
    walk(&root, &mut found)?;
    Ok(found)
}

/// Reads a component given by attributes only.
fn short_form(element: &XmlElement) -> Result<ShortForm, String> {
    let name = element.name.as_str();
    Ok(match name {
        "system" => {
            reject_unknown_attributes(element, allowed_attributes(name))?;
            let warning_at = integer_attribute(element, "warning-at", 1, 100)?.unwrap_or(75);
            let critical_at = integer_attribute(element, "critical-at", 1, 100)?.unwrap_or(90);
            if warning_at > critical_at {
                return Err(at(
                    element.line,
                    element.column,
                    "<system> warning-at must not be above critical-at",
                ));
            }
            ShortForm::System(SystemLayout {
                font_size: font_attribute(element, "font-size")?,
                warning_at: warning_at as u8,
                critical_at: critical_at as u8,
                items: system_items(element)?,
                drives: drives_attribute(element)?,
                cpu_label: text_attribute(element, "cpu-label", "CPU")?,
                memory_label: text_attribute(element, "memory-label", "メモリ")?,
                disk_label: template_attribute(
                    element,
                    "disk-label",
                    "{drive}: 空き",
                    &[("drive", "C")],
                )?,
                uptime_label: text_attribute(element, "uptime-label", "起動から")?,
            })
        }
        "sky" => {
            reject_unknown_attributes(element, allowed_attributes(name))?;
            let title = required(element, "title")?;
            if title.value.trim().is_empty()
                || title.value.chars().count() > 40
                || title.value.chars().any(char::is_control)
            {
                return Err(at(
                    title.line,
                    title.column,
                    "sky title must contain 1 to 40 printable characters",
                ));
            }
            ShortForm::Sky(SkyLayout {
                title: title.value.clone(),
                font_size: font_attribute(element, "font-size")?,
                rain_highlight_at: integer_attribute(element, "rain-highlight-at", 0, 101)?
                    .unwrap_or(50) as u8,
                rain_label: text_attribute(element, "rain-label", "降水確率")?,
                sunrise_label: text_attribute(element, "sunrise-label", "日の出")?,
                sunset_label: text_attribute(element, "sunset-label", "日の入り")?,
                moon_names: moon_names_attribute(element)?,
            })
        }
        "battery" => {
            reject_unknown_attributes(element, allowed_attributes(name))?;
            let warning_at = integer_attribute(element, "warning-at", 0, 100)?.unwrap_or(50);
            let critical_at = integer_attribute(element, "critical-at", 0, 100)?.unwrap_or(20);
            if critical_at > warning_at {
                return Err(at(
                    element.line,
                    element.column,
                    "<battery> critical-at must not be above warning-at",
                ));
            }
            ShortForm::Battery(BatteryLayout {
                font_size: font_attribute(element, "font-size")?,
                warning_at: warning_at as u8,
                critical_at: critical_at as u8,
            })
        }
        "clock" => {
            reject_unknown_attributes(element, allowed_attributes(name))?;
            let style = match element.attributes.get("style") {
                None => ClockStyle::Pixel,
                Some(attribute) => match attribute.value.trim() {
                    "pixel" => ClockStyle::Pixel,
                    "thin" => ClockStyle::Thin,
                    other => {
                        return Err(format!(
                            "{}:{}: <clock> style must be pixel or thin, not '{other}'",
                            attribute.line, attribute.column
                        ))
                    }
                },
            };
            let (default_date, default_time) = match style {
                ClockStyle::Pixel => ("{yyyy}/{MM}/{dd}", "{HH}:{mm}"),
                ClockStyle::Thin => ("{M}月{d}日", "{HH}:{mm}"),
            };
            let date_format = clock_format_attribute(
                element,
                "date-format",
                default_date,
                style,
                LocalDateTime::format_date,
            )?;
            let time_format = clock_format_attribute(
                element,
                "time-format",
                default_time,
                style,
                LocalDateTime::format_time,
            )?;
            ShortForm::Clock(ClockLayout {
                style,
                date_size: font_attribute(element, "date-size")?,
                time_size: font_attribute(element, "time-size")?,
                date_format,
                time_format,
            })
        }
        "week" => {
            reject_unknown_attributes(element, allowed_attributes(name))?;
            let offset = integer_attribute(element, "offset", 0, 2)?
                .ok_or_else(|| missing(element, "offset"))? as u8;
            let day_offset = integer_attribute(element, "day-offset", 0, 6)?.unwrap_or(0);
            let day_count = integer_attribute(element, "day-count", 1, 7 - day_offset)?
                .unwrap_or(7 - day_offset);
            let default_events = if offset == 0 { 2 } else { 1 };
            let detail_size = font_attribute(element, "detail-size")?;
            let show_weather = match element.attributes.get("weather") {
                // The forecast reaches only this week and next.
                None => offset < 2,
                Some(attribute) => match attribute.value.trim() {
                    "show" => true,
                    "hide" => false,
                    other => {
                        return Err(at(
                            attribute.line,
                            attribute.column,
                            &format!("<week> weather must be show or hide, not '{other}'"),
                        ))
                    }
                },
            };
            ShortForm::Week(WeekLayout {
                offset,
                day_offset: day_offset as u8,
                day_count: day_count as u8,
                date_size: font_attribute(element, "date-size")?,
                detail_size,
                max_events: integer_attribute(element, "max-events", 0, MAX_EVENTS_PER_DAY as u32)?
                    .unwrap_or(default_events) as u8,
                show_weather,
                weather_size: match element.attributes.get("weather-size") {
                    Some(_) => font_attribute(element, "weather-size")?,
                    None => detail_size,
                },
                more_text: template_attribute(element, "more-text", "ほか{n}件", &[("n", "3")])?,
            })
        }
        "news" => {
            reject_unknown_attributes(element, allowed_attributes(name))?;
            let title = required(element, "title")?;
            if title.value.trim().is_empty()
                || title.value.chars().count() > 40
                || title.value.chars().any(char::is_control)
            {
                return Err(at(
                    title.line,
                    title.column,
                    "news title must contain 1 to 40 printable characters",
                ));
            }
            ShortForm::News(NewsLayout {
                title: title.value.clone(),
                font_size: font_attribute(element, "font-size")?,
                max_items: integer_attribute(element, "max-items", 1, MAX_NEWS_ITEMS as u32)?
                    .ok_or_else(|| missing(element, "max-items"))?
                    as usize,
                columns: integer_attribute(element, "columns", 1, 4)?.unwrap_or(1) as u8,
                empty_text: text_attribute(element, "empty-text", "ニュースなし")?,
                stale_text: text_attribute(element, "stale-text", "データが古い")?,
            })
        }
        _ => unreachable!("only components have short forms"),
    })
}

/// Writes a layout back as normalized XML with every value spelled out.
pub fn to_xml(layout: &Layout) -> String {
    let mut output = format!(
        "<!-- Compiled by wallpaper-dashboard compile-layout. Edit the source XML instead. -->\n\
         <wallpaper version=\"{SOURCE_VERSION}\" background=\"{}\" panel=\"{}\" accent=\"{}\" \
         text=\"{}\" muted=\"{}\" saturday=\"{}\" holiday=\"{}\" warning=\"{}\" critical=\"{}\" \
         font=\"{}\"{} week-start=\"{}\" icon-sun=\"{}\" icon-cloud=\"{}\" \
         icon-dark-cloud=\"{}\" icon-rain=\"{}\" icon-snow=\"{}\" icon-fog=\"{}\" \
         icon-moon=\"{}\" padding=\"{}\" gap=\"{}\">\n",
        color_string(layout.background),
        color_string(layout.panel),
        color_string(layout.accent),
        color_string(layout.text),
        color_string(layout.muted),
        color_string(layout.saturday),
        color_string(layout.holiday),
        color_string(layout.warning),
        color_string(layout.critical),
        escape_attribute(&layout.font),
        layout
            .inner_padding
            .map(|padding| format!(" inner-padding=\"{}\"", format_percent(padding)))
            .unwrap_or_default(),
        layout.week_start.key(),
        color_string(layout.icons.sun),
        color_string(layout.icons.cloud),
        color_string(layout.icons.dark_cloud),
        color_string(layout.icons.rain),
        color_string(layout.icons.snow),
        color_string(layout.icons.fog),
        color_string(layout.icons.moon),
        format_percent(layout.root.padding),
        format_percent(layout.root.gap),
    );
    for child in &layout.root.children {
        write_node(&mut output, child, 1);
    }
    output.push_str("</wallpaper>\n");
    output
}

fn write_node(output: &mut String, node: &Node, depth: usize) {
    let indent = "  ".repeat(depth);
    let weight = node.weight;
    match &node.kind {
        NodeKind::Stack(stack) => {
            let name = node.kind.element_name();
            output.push_str(&format!(
                "{indent}<{name} weight=\"{weight}\" gap=\"{}\" padding=\"{}\">\n",
                format_percent(stack.gap),
                format_percent(stack.padding)
            ));
            for child in &stack.children {
                write_node(output, child, depth + 1);
            }
            output.push_str(&format!("{indent}</{name}>\n"));
        }
        NodeKind::Spacer => output.push_str(&format!("{indent}<spacer weight=\"{weight}\" />\n")),
        NodeKind::Component(component) => write_copy(output, &component.xml, depth, Some(weight)),
    }
}

/// Writes an element as read, attributes in name order. `weight` replaces
/// the element's own weight attribute.
fn write_copy(
    output: &mut String,
    element: &crate::layout::template::XmlCopy,
    depth: usize,
    weight: Option<u32>,
) {
    let indent = "  ".repeat(depth);
    output.push_str(&format!("{indent}<{}", element.name));
    if let Some(weight) = weight {
        output.push_str(&format!(" weight=\"{weight}\""));
    }
    for (name, value) in &element.attributes {
        if weight.is_some() && name == "weight" {
            continue;
        }
        output.push_str(&format!(" {name}=\"{}\"", escape_attribute(value)));
    }
    if element.children.is_empty() {
        output.push_str(" />\n");
        return;
    }
    output.push_str(">\n");
    for child in &element.children {
        write_copy(output, child, depth + 1, None);
    }
    output.push_str(&format!("{indent}</{}>\n", element.name));
}

pub(crate) fn escape_attribute(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            character => escaped.push(character),
        }
    }
    escaped
}

fn font_attribute(element: &XmlElement, name: &str) -> Result<u32, String> {
    let attribute = required(element, name)?;
    let value = parse_percent(&attribute.value)
        .map_err(|message| at(attribute.line, attribute.column, &message))?;
    if !(25..=1_000).contains(&value) {
        return Err(at(
            attribute.line,
            attribute.column,
            &format!("{name} must be between 0.25% and 10%"),
        ));
    }
    Ok(value)
}

/// Optional gap/padding, as a percentage of the canvas height (default 0%).
fn length_attribute(element: &XmlElement, name: &str) -> Result<u32, String> {
    let Some(attribute) = element.attributes.get(name) else {
        return Ok(0);
    };
    let value = parse_percent(&attribute.value)
        .map_err(|message| at(attribute.line, attribute.column, &message))?;
    if value > MAX_LENGTH {
        return Err(at(
            attribute.line,
            attribute.column,
            &format!(
                "{name} must be between 0% and {}",
                format_percent(MAX_LENGTH)
            ),
        ));
    }
    Ok(value)
}

fn integer_attribute(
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
        _ => Err(at(
            attribute.line,
            attribute.column,
            &format!("{name} must be an integer from {minimum} to {maximum}"),
        )),
    }
}

fn color_attribute(element: &XmlElement, name: &str) -> Result<[u8; 3], String> {
    let attribute = required(element, name)?;
    parse_color(&attribute.value).map_err(|message| at(attribute.line, attribute.column, &message))
}

fn optional_color_attribute(
    element: &XmlElement,
    name: &str,
    default: [u8; 3],
) -> Result<[u8; 3], String> {
    match element.attributes.get(name) {
        Some(_) => color_attribute(element, name),
        None => Ok(default),
    }
}

/// A label or message: up to 40 printable characters, empty allowed (the
/// text is then left out).
fn text_attribute(element: &XmlElement, name: &str, default: &str) -> Result<String, String> {
    let Some(attribute) = element.attributes.get(name) else {
        return Ok(default.to_owned());
    };
    let value = &attribute.value;
    if value.chars().count() > MAX_TEXT_CHARS || value.chars().any(char::is_control) {
        return Err(at(
            attribute.line,
            attribute.column,
            &format!("{name} must be up to {MAX_TEXT_CHARS} printable characters"),
        ));
    }
    Ok(value.clone())
}

/// A text with `{name}` placeholders, checked against the names it may use.
fn template_attribute(
    element: &XmlElement,
    name: &str,
    default: &str,
    sample: &[(&str, &str)],
) -> Result<String, String> {
    let value = text_attribute(element, name, default)?;
    if let Err(message) = fill_template(&value, sample) {
        let attribute = required(element, name)?;
        return Err(at(
            attribute.line,
            attribute.column,
            &format!("{name}: {message}"),
        ));
    }
    Ok(value)
}

/// One of a fixed set of words, or `None` when the attribute is absent.
fn choice_attribute<'a>(
    element: &XmlElement,
    name: &str,
    choices: &[&'a str],
) -> Result<Option<&'a str>, String> {
    let Some(attribute) = element.attributes.get(name) else {
        return Ok(None);
    };
    let value = attribute.value.trim();
    choices
        .iter()
        .find(|choice| **choice == value)
        .map(|choice| Some(*choice))
        .ok_or_else(|| {
            at(
                attribute.line,
                attribute.column,
                &format!("{name} must be {}, not '{value}'", choices.join(" or ")),
            )
        })
}

/// `items="cpu memory disks uptime"`: what the PC panel shows, in order.
fn system_items(element: &XmlElement) -> Result<Vec<SystemItem>, String> {
    let Some(attribute) = element.attributes.get("items") else {
        return Ok(SystemItem::ALL.to_vec());
    };
    let mut items = Vec::new();
    for word in attribute.value.split_whitespace() {
        let item = SystemItem::ALL
            .into_iter()
            .find(|item| item.key() == word)
            .ok_or_else(|| {
                at(
                    attribute.line,
                    attribute.column,
                    &format!("items may list cpu, memory, disks and uptime, not '{word}'"),
                )
            })?;
        if items.contains(&item) {
            return Err(at(
                attribute.line,
                attribute.column,
                &format!("items lists '{word}' twice"),
            ));
        }
        items.push(item);
    }
    if items.is_empty() {
        return Err(at(
            attribute.line,
            attribute.column,
            "items must list at least one of cpu, memory, disks and uptime",
        ));
    }
    Ok(items)
}

/// `drives="C D"`: drive letters to show; absent shows every fixed drive.
fn drives_attribute(element: &XmlElement) -> Result<Option<Vec<char>>, String> {
    let Some(attribute) = element.attributes.get("drives") else {
        return Ok(None);
    };
    let mut drives = Vec::new();
    for word in attribute.value.split_whitespace() {
        let letter = word.trim_end_matches(':');
        let mut characters = letter.chars();
        match (characters.next(), characters.next()) {
            (Some(letter), None) if letter.is_ascii_alphabetic() => {
                let letter = letter.to_ascii_uppercase();
                if !drives.contains(&letter) {
                    drives.push(letter);
                }
            }
            _ => {
                return Err(at(
                    attribute.line,
                    attribute.column,
                    &format!("drives must be drive letters such as \"C D\", not '{word}'"),
                ))
            }
        }
    }
    Ok(Some(drives))
}

/// `moon-names`: nine names separated by commas, from the new moon on.
fn moon_names_attribute(element: &XmlElement) -> Result<[String; MOON_PHASES], String> {
    let Some(attribute) = element.attributes.get("moon-names") else {
        return Ok(DEFAULT_MOON_NAMES.map(str::to_owned));
    };
    let names: Vec<String> = attribute
        .value
        .split(',')
        .map(|name| name.trim().to_owned())
        .collect();
    let valid = names.len() == MOON_PHASES
        && names.iter().all(|name| {
            name.chars().count() <= MAX_TEXT_CHARS && !name.chars().any(char::is_control)
        });
    names.try_into().ok().filter(|_| valid).ok_or_else(|| {
        at(
            attribute.line,
            attribute.column,
            &format!(
                "moon-names must be {MOON_PHASES} names separated by commas ({})",
                DEFAULT_MOON_NAMES.join(",")
            ),
        )
    })
}

/// A clock template, tried on a sample time. The pixel style draws only the
/// characters it has dots for.
fn clock_format_attribute(
    element: &XmlElement,
    name: &str,
    default: &str,
    style: ClockStyle,
    format: fn(LocalDateTime, &str) -> Result<String, String>,
) -> Result<String, String> {
    let value = text_attribute(element, name, default)?;
    let failure = |message: &str| match element.attributes.get(name) {
        Some(attribute) => at(
            attribute.line,
            attribute.column,
            &format!("{name}: {message}"),
        ),
        None => message.to_owned(),
    };
    for (hour, minute) in [(0, 5), (13, 59)] {
        let sample = LocalDateTime {
            year: 2026,
            month: 12,
            day: 21,
            hour,
            minute,
        };
        let text = format(sample, &value).map_err(|message| failure(&message))?;
        if style == ClockStyle::Pixel {
            if let Some(character) = text
                .chars()
                .find(|character| !crate::render::has_pixel_glyph(*character))
            {
                return Err(failure(&format!(
                    "the pixel clock cannot draw '{character}'; use style=\"thin\" or only \
                     digits and : / . - AMP"
                )));
            }
        }
    }
    Ok(value)
}

/// A typeface name as Windows takes it: 1 to 31 printable characters.
fn font_face_attribute(element: &XmlElement) -> Result<String, String> {
    let Some(attribute) = element.attributes.get("font") else {
        return Ok(DEFAULT_FONT.to_owned());
    };
    let face = attribute.value.trim();
    if face.is_empty() || face.chars().count() > 31 || face.chars().any(char::is_control) {
        return Err(at(
            attribute.line,
            attribute.column,
            "font must be a typeface name of 1 to 31 printable characters",
        ));
    }
    Ok(face.to_owned())
}

/// Attributes each element accepts. layouts/layout-v2.xsd declares the same
/// names; a test keeps the two in step.
pub(crate) fn allowed_attributes(element: &str) -> &'static [&'static str] {
    match element {
        "wallpaper" => &[
            "version",
            "background",
            "panel",
            "accent",
            "text",
            "muted",
            "saturday",
            "holiday",
            "warning",
            "critical",
            "font",
            "inner-padding",
            "week-start",
            "icon-sun",
            "icon-cloud",
            "icon-dark-cloud",
            "icon-rain",
            "icon-snow",
            "icon-fog",
            "icon-moon",
            "padding",
            "gap",
            "xmlns:xsi",
            "xsi:noNamespaceSchemaLocation",
        ],
        "row" | "column" => &["weight", "gap", "padding"],
        "spacer" => &["weight"],
        "system" => &[
            "weight",
            "font-size",
            "warning-at",
            "critical-at",
            "items",
            "drives",
            "cpu-label",
            "memory-label",
            "disk-label",
            "uptime-label",
        ],
        "sky" => &[
            "weight",
            "title",
            "font-size",
            "rain-highlight-at",
            "rain-label",
            "sunrise-label",
            "sunset-label",
            "moon-names",
        ],
        "battery" => &["weight", "font-size", "warning-at", "critical-at"],
        "clock" => &[
            "weight",
            "style",
            "date-size",
            "time-size",
            "date-format",
            "time-format",
        ],
        "week" => &[
            "weight",
            "offset",
            "day-offset",
            "day-count",
            "date-size",
            "detail-size",
            "max-events",
            "weather",
            "weather-size",
            "more-text",
        ],
        "news" => &[
            "weight",
            "title",
            "font-size",
            "max-items",
            "columns",
            "empty-text",
            "stale-text",
        ],
        _ => &[],
    }
}

fn required<'a>(element: &'a XmlElement, name: &str) -> Result<&'a Attribute, String> {
    element
        .attributes
        .get(name)
        .ok_or_else(|| missing(element, name))
}

fn missing(element: &XmlElement, name: &str) -> String {
    at(
        element.line,
        element.column,
        &format!("<{}> is missing required attribute '{name}'", element.name),
    )
}

fn reject_unknown_attributes(element: &XmlElement, allowed: &[&str]) -> Result<(), String> {
    for (name, attribute) in &element.attributes {
        if !allowed.contains(&name.as_str()) {
            return Err(at(
                attribute.line,
                attribute.column,
                &format!("unknown attribute '{name}' on <{}>", element.name),
            ));
        }
    }
    Ok(())
}

fn at(line: usize, column: usize, message: &str) -> String {
    format!("{line}:{column}: {message}")
}

#[derive(Debug, Clone)]
pub(crate) struct Attribute {
    pub(crate) value: String,
    line: usize,
    column: usize,
}

impl Attribute {
    /// `message`, prefixed with where the attribute is.
    pub(crate) fn at(&self, message: &str) -> String {
        at(self.line, self.column, message)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct XmlElement {
    pub(crate) name: String,
    pub(crate) attributes: BTreeMap<String, Attribute>,
    pub(crate) children: Vec<XmlElement>,
    line: usize,
    column: usize,
    self_closing: bool,
}

impl XmlElement {
    /// `message`, prefixed with where the element starts.
    pub(crate) fn at(&self, message: &str) -> String {
        at(self.line, self.column, message)
    }
}

struct XmlParser {
    chars: Vec<char>,
    index: usize,
    line: usize,
    column: usize,
}

impl XmlParser {
    fn new(input: &str) -> Self {
        Self {
            chars: input.chars().collect(),
            index: 0,
            line: 1,
            column: 1,
        }
    }

    fn parse_start_tag(&mut self) -> Result<XmlElement, String> {
        let line = self.line;
        let column = self.column;
        self.expect('<')?;
        if matches!(self.peek(), Some('!') | Some('?') | Some('/')) {
            return Err(self.failure("expected a start element"));
        }
        let name = self.parse_name()?;
        let mut attributes = BTreeMap::new();
        loop {
            let separator_line = self.line;
            let separator_column = self.column;
            let had_space = self.skip_whitespace();
            if self.starts_with("/>") {
                self.consume("/>")?;
                return Ok(XmlElement {
                    name,
                    attributes,
                    children: Vec::new(),
                    line,
                    column,
                    self_closing: true,
                });
            }
            if self.peek() == Some('>') {
                self.next();
                return Ok(XmlElement {
                    name,
                    attributes,
                    children: Vec::new(),
                    line,
                    column,
                    self_closing: false,
                });
            }
            if !had_space {
                return Err(at(
                    separator_line,
                    separator_column,
                    "expected whitespace before attribute",
                ));
            }
            let attribute_line = self.line;
            let attribute_column = self.column;
            let attribute_name = self.parse_name()?;
            self.skip_whitespace();
            self.expect('=')?;
            self.skip_whitespace();
            let value = self.parse_quoted_value()?;
            if attributes.contains_key(&attribute_name) {
                return Err(at(
                    attribute_line,
                    attribute_column,
                    &format!("duplicate attribute '{attribute_name}'"),
                ));
            }
            attributes.insert(
                attribute_name,
                Attribute {
                    value,
                    line: attribute_line,
                    column: attribute_column,
                },
            );
        }
    }

    fn parse_end_tag(&mut self) -> Result<(String, usize, usize), String> {
        let line = self.line;
        let column = self.column;
        self.consume("</")?;
        let name = self.parse_name()?;
        self.skip_whitespace();
        self.expect('>')?;
        Ok((name, line, column))
    }

    fn parse_name(&mut self) -> Result<String, String> {
        let mut name = String::new();
        while let Some(character) = self.peek() {
            // ':' only for the schema reference (xmlns:xsi, xsi:...).
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | ':') {
                name.push(character);
                self.next();
            } else {
                break;
            }
        }
        if name.is_empty()
            || !name
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic())
        {
            return Err(self.failure("expected an element or attribute name"));
        }
        Ok(name)
    }

    fn parse_quoted_value(&mut self) -> Result<String, String> {
        if self.peek() != Some('"') {
            return Err(self.failure("attribute values must use double quotes"));
        }
        self.next();
        let mut value = String::new();
        loop {
            match self.next() {
                Some('"') => return Ok(value),
                Some('&') => value.push(self.parse_entity()?),
                Some('<') => return Err(self.failure("'<' is not allowed in an attribute value")),
                Some(character) if character.is_control() => {
                    return Err(self.failure("control characters are not allowed in attributes"))
                }
                Some(character) => value.push(character),
                None => return Err(self.failure("unterminated attribute value")),
            }
        }
    }

    fn parse_entity(&mut self) -> Result<char, String> {
        let mut entity = String::new();
        loop {
            match self.next() {
                Some(';') => break,
                Some(character) if character.is_ascii_alphanumeric() => entity.push(character),
                _ => return Err(self.failure("invalid XML entity")),
            }
        }
        match entity.as_str() {
            "amp" => Ok('&'),
            "lt" => Ok('<'),
            "gt" => Ok('>'),
            "quot" => Ok('"'),
            "apos" => Ok('\''),
            _ => Err(self.failure("only the five built-in XML entities are supported")),
        }
    }

    fn skip_misc(&mut self) -> Result<(), String> {
        loop {
            self.skip_whitespace();
            if self.starts_with("<!--") {
                self.consume("<!--")?;
                while !self.starts_with("-->") {
                    if self.next().is_none() {
                        return Err(self.failure("unterminated XML comment"));
                    }
                }
                self.consume("-->")?;
            } else {
                return Ok(());
            }
        }
    }

    fn skip_whitespace(&mut self) -> bool {
        let start = self.index;
        while self.peek().is_some_and(char::is_whitespace) {
            self.next();
        }
        self.index != start
    }

    fn starts_with(&self, value: &str) -> bool {
        let mut remaining = self.chars[self.index..].iter().copied();
        value
            .chars()
            .all(|expected| remaining.next() == Some(expected))
    }

    fn consume(&mut self, value: &str) -> Result<(), String> {
        for expected in value.chars() {
            self.expect(expected)?;
        }
        Ok(())
    }

    fn expect(&mut self, expected: char) -> Result<(), String> {
        if self.next() == Some(expected) {
            Ok(())
        } else {
            Err(self.failure(&format!("expected '{expected}'")))
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.index).copied()
    }

    fn next(&mut self) -> Option<char> {
        let character = self.peek()?;
        self.index += 1;
        if character == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(character)
    }

    fn is_eof(&self) -> bool {
        self.index >= self.chars.len()
    }

    fn failure(&self, message: &str) -> String {
        at(self.line, self.column, message)
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_source, to_xml};
    use crate::clock::LocalDateTime;
    use crate::layout::{
        ClockStyle, IconColors, NodeKind, SystemItem, WeekStart, DEFAULT_MOON_NAMES,
    };

    const BUNDLED: &str = include_str!("../../layouts/calendar-dashboard.xml");
    /// The bundled layout as it was before <days>: three <week> elements.
    const WEEKS_V2: &str = include_str!("testdata/weeks-v2.xml");

    use super::{short_forms, ShortForm};
    use crate::layout::template::Scope;

    /// The weeks the placed <days> and <week> elements show.
    fn week_offsets(source: &str) -> Vec<u8> {
        let layout = parse_source(source).expect("layout is valid");
        layout
            .resolve(1_920, 1_080)
            .expect("layout fits")
            .iter()
            .filter_map(|item| match item.kind {
                NodeKind::Component(component) => match &component.scope {
                    Scope::Days(days) => Some(days.week),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    #[test]
    fn bundled_xml_places_all_three_weeks() {
        assert_eq!(week_offsets(BUNDLED), vec![0, 1, 2]);
        assert_eq!(week_offsets(WEEKS_V2), vec![0, 1, 2]);
    }

    #[test]
    fn day_ranges_can_share_a_row_with_different_weights() {
        let source = r##"<wallpaper version="2" background="#111111" panel="#222222"
            accent="#333333" text="#444444" muted="#555555" week-start="monday">
          <row>
            <week offset="0" day-offset="0" day-count="5" weight="10"
                  date-size="2%" detail-size="1%" max-events="12"/>
            <week offset="0" day-offset="5" day-count="2" weight="2"
                  date-size="1%" detail-size="1%"/>
          </row>
        </wallpaper>"##;
        let layout = parse_source(source).unwrap();
        assert_eq!(parse_source(&to_xml(&layout)).unwrap(), layout);
        let placed = layout.resolve(1200, 800).unwrap();
        assert_eq!(placed.len(), 2);
        assert_eq!(placed[0].region.width, 1000);
        assert_eq!(placed[1].region.width, 200);
        let Some(ShortForm::Week(week)) = short_forms(source).unwrap().first().cloned() else {
            panic!("expected week");
        };
        assert_eq!(
            (week.day_offset, week.day_count, week.max_events),
            (0, 5, 12)
        );
        let NodeKind::Component(component) = placed[1].kind else {
            panic!("expected days");
        };
        let Scope::Days(days) = &component.scope else {
            panic!("expected days");
        };
        assert_eq!((days.day_offset, days.day_count), (5, 2));
        assert!(parse_source(&source.replace("day-count=\"2\"", "day-count=\"3\"")).is_err());
    }

    #[test]
    fn one_two_one_two_heights_need_only_weights() {
        let source = r##"<wallpaper version="2" background="#111111" panel="#222222"
            accent="#333333" text="#444444" muted="#555555">
          <row weight="1">
            <battery weight="3" font-size="2%" />
            <clock date-size="2%" time-size="8%" />
          </row>
          <week weight="2" offset="0" date-size="1.5%" detail-size="1%" />
          <row weight="1">
            <week offset="1" date-size="1%" detail-size="1%" />
            <week offset="2" date-size="1%" detail-size="1%" />
          </row>
          <news weight="2" title="ニュース" font-size="1.5%" max-items="3" />
        </wallpaper>"##;
        let layout = parse_source(source).expect("valid layout");
        let placed = layout.resolve(1_920, 1_080).expect("fits");
        let height_of = |name: &str| {
            placed
                .iter()
                .find(|item| item.kind.element_name() == name)
                .map(|item| item.region.height)
                .expect("component placed")
        };
        assert_eq!(height_of("clock"), 180);
        assert_eq!(placed[2].region.height, 360, "this week");
        assert_eq!(placed[3].region.height, 180, "next week");
        assert_eq!(height_of("news"), 360);
    }

    #[test]
    fn normalized_xml_round_trips() {
        let layout = parse_source(BUNDLED).expect("bundled layout is valid");
        let encoded = to_xml(&layout);
        assert_eq!(
            parse_source(&encoded).expect("normalized XML is valid"),
            layout
        );
    }

    #[test]
    fn schema_declares_exactly_the_attributes_the_parser_accepts() {
        const SCHEMA: &str = include_str!("../../layouts/layout-v2.xsd");
        let mut checked = 0;
        for chunk in SCHEMA.split("<xs:complexType name=\"").skip(1) {
            let (name, rest) = chunk.split_once('"').unwrap();
            let body = rest.split("</xs:complexType>").next().unwrap();
            let mut declared: Vec<&str> = body
                .split("<xs:attribute name=\"")
                .skip(1)
                .map(|attribute| attribute.split('"').next().unwrap())
                .collect();
            let allowed = match name.strip_prefix("cell-") {
                Some(block) => crate::layout::template::allowed_attributes(block),
                None if matches!(name, "define" | "use") => {
                    crate::layout::template::allowed_attributes(name)
                }
                None => {
                    let mut names = super::allowed_attributes(name).to_vec();
                    for extra in crate::layout::template::component_attributes(name) {
                        if !names.contains(extra) {
                            names.push(extra);
                        }
                    }
                    Box::leak(names.into_boxed_slice())
                }
            };
            let mut accepted: Vec<&str> = allowed
                .iter()
                .copied()
                // The schema reference itself is XML Schema's, not ours.
                .filter(|attribute| !attribute.contains(':'))
                .collect();
            declared.sort_unstable();
            accepted.sort_unstable();
            assert_eq!(declared, accepted, "<{name}> in layout-v2.xsd");
            checked += 1;
        }
        // wallpaper, row, column, spacer, the six components, days, define,
        // use and the thirteen building blocks (with <when>).
        assert_eq!(checked, 26);
    }

    #[test]
    fn the_schema_reference_is_accepted_and_other_prefixes_are_not() {
        let layout = parse_source(BUNDLED).expect("bundled layout is valid");
        assert!(BUNDLED.contains("xsi:noNamespaceSchemaLocation=\"layout-v2.xsd\""));
        let without = BUNDLED
            .replacen(
                "xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"",
                "",
                1,
            )
            .replacen("xsi:noNamespaceSchemaLocation=\"layout-v2.xsd\"", "", 1);
        assert_eq!(parse_source(&without).unwrap(), layout);
        let error = parse_source(&BUNDLED.replacen("version=", "xsi:type=\"x\" version=", 1))
            .expect_err("unknown prefixed attribute");
        assert!(error.contains("xsi:type"), "{error}");
    }

    #[test]
    fn appearance_attributes_have_todays_defaults_and_round_trip() {
        let layout = parse_source(WEEKS_V2).expect("bundled layout is valid");
        assert_eq!(layout.warning, super::DEFAULT_WARNING);
        assert_eq!(layout.critical, super::DEFAULT_CRITICAL);
        assert_eq!(layout.font, "DotGothic16");
        assert_eq!(layout.inner_padding, None);
        let weeks: Vec<(bool, u32, u32)> = short_forms(WEEKS_V2)
            .unwrap()
            .into_iter()
            .filter_map(|form| match form {
                ShortForm::Week(week) => {
                    Some((week.show_weather, week.weather_size, week.detail_size))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            weeks.iter().map(|week| week.0).collect::<Vec<_>>(),
            [true, true, false]
        );
        assert!(weeks.iter().all(|week| week.1 == week.2));

        let custom = WEEKS_V2
            .replacen(
                "padding=\"3.00%\"",
                "warning=\"#112233\" critical=\"#445566\" font=\"Meiryo\" \
                 inner-padding=\"0.50%\" padding=\"3.00%\"",
                1,
            )
            .replacen(
                "max-events=\"5\" />",
                "max-events=\"5\" weather=\"hide\" weather-size=\"1.20%\" />",
                1,
            )
            .replacen(
                "<system weight=\"2\" font-size=\"2.00%\" />",
                "<system weight=\"2\" font-size=\"2.00%\" warning-at=\"60\" critical-at=\"80\" />",
                1,
            );
        let parsed = parse_source(&custom).expect("custom attributes are valid");
        assert_eq!(parsed.warning, [0x11, 0x22, 0x33]);
        assert_eq!(parsed.font, "Meiryo");
        assert_eq!(parsed.inner_padding, Some(50));
        assert_eq!(parse_source(&to_xml(&parsed)).unwrap(), parsed);

        for (from, to, message) in [
            (
                "font-size=\"2.00%\" />",
                "font-size=\"2.00%\" warning-at=\"95\" />",
                "warning-at must not be above",
            ),
            (
                "max-events=\"5\" />",
                "max-events=\"5\" weather=\"yes\" />",
                "weather must be show or hide",
            ),
            (
                "padding=\"3.00%\"",
                "font=\"\" padding=\"3.00%\"",
                "font must be a typeface name",
            ),
        ] {
            let error = parse_source(&WEEKS_V2.replacen(from, to, 1)).expect_err(message);
            assert!(error.contains(message), "{error}");
        }
    }

    #[test]
    fn clock_style_is_thin_or_pixel() {
        let style = |source: &str| {
            parse_source(source).expect("valid layout");
            short_forms(source)
                .unwrap()
                .into_iter()
                .find_map(|form| match form {
                    ShortForm::Clock(clock) => Some(clock.style),
                    _ => None,
                })
                .expect("clock placed")
        };
        assert_eq!(style(WEEKS_V2), ClockStyle::Pixel);
        let thin = WEEKS_V2.replacen("style=\"pixel\"", "style=\"thin\"", 1);
        assert_eq!(style(&thin), ClockStyle::Thin);
        let default = WEEKS_V2.replacen(" style=\"pixel\"", "", 1);
        assert_eq!(style(&default), ClockStyle::Pixel);
        let error = parse_source(&WEEKS_V2.replacen("style=\"pixel\"", "style=\"bold\"", 1))
            .expect_err("unknown style");
        assert!(error.contains("style must be pixel or thin"), "{error}");
    }

    #[test]
    fn version_one_layouts_explain_the_migration() {
        let source = BUNDLED.replacen("version=\"2\"", "version=\"1\"", 1);
        let error = parse_source(&source).expect_err("v1 must fail");
        assert!(error.contains("no longer supported"), "{error}");
    }

    #[test]
    fn unsupported_elements_report_their_source_location() {
        let line = WEEKS_V2
            .lines()
            .position(|line| line.contains("<news"))
            .expect("sample has a news element")
            + 1;
        let source = WEEKS_V2.replace("<news ", "<widget ");
        let error = parse_source(&source).expect_err("unknown element must fail");
        assert!(error.contains("unsupported element <widget>"), "{error}");
        assert!(error.starts_with(&format!("{line}:")), "{error}");
    }

    #[test]
    fn structural_mistakes_are_rejected() {
        let wrap = |body: &str| {
            format!(
                r##"<wallpaper version="2" background="#111111" panel="#222222" accent="#333333" text="#444444" muted="#555555">{body}</wallpaper>"##
            )
        };
        let cases = [
            ("<row></row>", "must contain at least one element"),
            ("<row><spacer /></column>", "expected </row>"),
            (
                "<clock date-size=\"2%\" time-size=\"8%\"><spacer /></clock>",
                "written without child elements",
            ),
            ("<spacer weight=\"0\" />", "weight must be an integer"),
            ("<spacer width=\"10%\" />", "unknown attribute 'width'"),
            (
                "<week offset=\"3\" date-size=\"1%\" detail-size=\"1%\" />",
                "offset must be an integer from 0 to 2",
            ),
            ("<row gap=\"25%\"><spacer /></row>", "gap must be between"),
        ];
        for (body, expected) in cases {
            let error = parse_source(&wrap(body)).expect_err(body);
            assert!(error.contains(expected), "{body}: {error}");
        }
    }

    #[test]
    fn words_items_formats_and_colors_are_read_and_round_trip() {
        let source = r##"<wallpaper version="2" background="#111111" panel="#222222"
            accent="#333333" text="#444444" muted="#555555" week-start="monday"
            icon-sun="#FF0000" icon-moon="#0000FF">
          <row>
            <system font-size="2%" items="uptime cpu disks" drives="c D:"
                cpu-label="負荷" memory-label="" disk-label="{drive}ドライブ" uptime-label="稼働" />
            <clock style="thin" date-size="2%" time-size="8%"
                date-format="{yyyy}年{M}月{d}日({ddd})" time-format="{h}:{mm} {ampm}" />
          </row>
          <week offset="0" date-size="1.5%" detail-size="1%" more-text="+{n}" />
          <row>
            <news title="N" font-size="1.5%" max-items="3" empty-text="なし" stale-text="" />
            <sky title="S" font-size="1.5%" rain-label="雨" sunrise-label="出" sunset-label="入"
                moon-names="a,b,c,d,e,f,g,h,i" />
          </row>
        </wallpaper>"##;
        let layout = parse_source(source).expect("valid layout");
        assert_eq!(layout.week_start, WeekStart::Monday);
        assert_eq!(layout.icons.sun, [255, 0, 0]);
        assert_eq!(layout.icons.moon, [0, 0, 255]);
        assert_eq!(layout.icons.cloud, IconColors::default().cloud);
        let forms = short_forms(source).unwrap();
        let find = |wanted: &str| {
            forms
                .iter()
                .find(|form| {
                    let name = match form {
                        ShortForm::System(_) => "system",
                        ShortForm::Clock(_) => "clock",
                        ShortForm::Sky(_) => "sky",
                        _ => "",
                    };
                    name == wanted
                })
                .unwrap()
                .clone()
        };
        let ShortForm::System(system) = find("system") else {
            unreachable!()
        };
        assert_eq!(
            system.items,
            vec![SystemItem::Uptime, SystemItem::Cpu, SystemItem::Disks]
        );
        assert_eq!(system.drives, Some(vec!['C', 'D']));
        assert_eq!(system.memory_label, "");
        let ShortForm::Clock(clock) = find("clock") else {
            unreachable!()
        };
        let evening = LocalDateTime {
            year: 2026,
            month: 12,
            day: 21,
            hour: 20,
            minute: 5,
        };
        assert_eq!(
            evening.format_date(&clock.date_format).unwrap(),
            "2026年12月21日(月)"
        );
        assert_eq!(evening.format_time(&clock.time_format).unwrap(), "8:05 PM");
        let ShortForm::Sky(sky) = find("sky") else {
            unreachable!()
        };
        assert_eq!(sky.moon_names[8], "i");
        assert_eq!(parse_source(&to_xml(&layout)).unwrap(), layout);
    }

    #[test]
    fn todays_words_are_the_defaults() {
        let layout = parse_source(WEEKS_V2).expect("bundled layout is valid");
        assert_eq!(layout.week_start, WeekStart::Sunday);
        assert_eq!(layout.icons, IconColors::default());
        for form in short_forms(WEEKS_V2).unwrap() {
            match form {
                ShortForm::System(system) => {
                    assert_eq!(system.items, SystemItem::ALL.to_vec());
                    assert_eq!(system.drives, None);
                    assert_eq!(
                        (system.cpu_label.as_str(), system.disk_label.as_str()),
                        ("CPU", "{drive}: 空き")
                    );
                }
                ShortForm::Clock(clock) => {
                    assert_eq!(
                        (clock.date_format.as_str(), clock.time_format.as_str()),
                        ("{yyyy}/{MM}/{dd}", "{HH}:{mm}")
                    );
                }
                ShortForm::Week(week) => assert_eq!(week.more_text, "ほか{n}件"),
                ShortForm::News(news) => {
                    assert_eq!(
                        (news.empty_text.as_str(), news.stale_text.as_str()),
                        ("ニュースなし", "データが古い")
                    );
                }
                ShortForm::Sky(sky) => {
                    assert_eq!(sky.rain_label, "降水確率");
                    assert_eq!(sky.moon_names, DEFAULT_MOON_NAMES.map(str::to_owned));
                }
                _ => {}
            }
        }
    }

    #[test]
    fn short_form_words_are_shown_as_written() {
        let title = "見出し{n}と}{attribution}あいうえおかきくけこさしすせそ";
        let source = format!(
            r##"<wallpaper version="2" background="#111111" panel="#222222" accent="#333333" text="#444444" muted="#555555">
              <news title="{title}" font-size="1%" max-items="5" />
              <sky title="空{{" rain-label="{{rain}}" font-size="1%" />
              <system font-size="9%" />
            </wallpaper>"##
        );
        let layout = parse_source(&source).expect("braces and long titles are words");
        let xml = to_xml(&layout);
        assert!(xml.contains("見出し{{n}}と}}{{attribution}}"), "{xml}");
        assert!(xml.contains(r#"value="{{rain}}""#), "{xml}");
        // 9% text: items wider than 20% of the height.
        assert!(xml.contains(r#"item-width="49.95%""#), "{xml}");
        assert_eq!(parse_source(&xml).unwrap(), layout);
    }

    #[test]
    fn a_layout_too_large_when_written_out_is_not_compiled() {
        let weeks = r#"<week offset="0" date-size="1%" detail-size="1%" />"#.repeat(40);
        let source = format!(
            r##"<wallpaper version="2" background="#111111" panel="#222222" accent="#333333" text="#444444" muted="#555555"><row>{weeks}</row></wallpaper>"##
        );
        let dir = std::env::temp_dir().join(format!(
            "wallpaper-dashboard-compile-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("layout.xml");
        let output = dir.join("layout.compiled.xml");
        std::fs::write(&input, &source).unwrap();
        let error = super::compile_file(&input, &output)
            .expect_err("too large")
            .to_string();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(error.contains("written out in full"), "{error}");
        assert!(!output.exists());
    }

    #[test]
    fn mistakes_in_words_items_and_formats_are_reported() {
        let wrap = |body: &str| {
            format!(
                r##"<wallpaper version="2" background="#111111" panel="#222222" accent="#333333" text="#444444" muted="#555555">{body}</wallpaper>"##
            )
        };
        for (body, expected) in [
            (
                r#"<clock date-size="2%" time-size="8%" date-format="{M}月" />"#,
                "cannot draw '月'",
            ),
            (
                r#"<clock date-size="2%" time-size="8%" time-format="{HH}:{mn}" />"#,
                "uses {mn}",
            ),
            (
                r#"<clock style="thin" date-size="2%" time-size="8%" date-format="{M" />"#,
                "without '}'",
            ),
            (r#"<system font-size="2%" items="cpu gpu" />"#, "not 'gpu'"),
            (r#"<system font-size="2%" items="cpu cpu" />"#, "twice"),
            (r#"<system font-size="2%" items="" />"#, "at least one"),
            (r#"<system font-size="2%" drives="C1" />"#, "not 'C1'"),
            (
                r#"<system font-size="2%" disk-label="{letter}" />"#,
                "uses {letter}",
            ),
            (
                r#"<week offset="0" date-size="1%" detail-size="1%" more-text="{count}" />"#,
                "uses {count}",
            ),
            (
                r#"<sky title="S" font-size="1%" moon-names="a,b" />"#,
                "9 names",
            ),
            (
                r#"<news title="N" font-size="1%" max-items="1" empty-text="0123456789012345678901234567890123456789X" />"#,
                "up to 40",
            ),
        ] {
            let error = parse_source(&wrap(body)).expect_err(body);
            assert!(error.contains(expected), "{body}: {error}");
        }
        let error = parse_source(
            &wrap(r#"<spacer />"#).replace("version=\"2\"", "version=\"2\" week-start=\"friday\""),
        )
        .expect_err("week-start");
        assert!(error.contains("sunday or monday"), "{error}");
    }
}
