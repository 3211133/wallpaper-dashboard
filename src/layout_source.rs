use crate::layout::{
    parse_color, parse_percent, CalendarLayout, ClockLayout, HeaderLayout, Layout, NewsLayout,
    Region,
};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

type AppResult<T> = Result<T, Box<dyn Error>>;
const MAX_SOURCE_BYTES: u64 = 262_144;

pub fn compile_file(source_path: &Path, output_path: &Path) -> AppResult<()> {
    let metadata = fs::metadata(source_path)
        .map_err(|error| format!("cannot read {}: {error}", source_path.display()))?;
    if metadata.len() > MAX_SOURCE_BYTES {
        return Err(format!(
            "{} exceeds the {} byte layout source limit",
            source_path.display(),
            MAX_SOURCE_BYTES
        )
        .into());
    }
    let source = fs::read_to_string(source_path)
        .map_err(|error| format!("cannot read {}: {error}", source_path.display()))?;
    let source = source.trim_start_matches('\u{feff}');
    let layout =
        parse_source(source).map_err(|message| format!("{}: {message}", source_path.display()))?;
    crate::layout_ir::write_file(output_path, &layout)?;
    Ok(())
}

pub(crate) fn parse_source(source: &str) -> Result<Layout, String> {
    let mut parser = XmlParser::new(source);
    parser.skip_misc()?;
    let root = parser.parse_start_tag()?;
    if root.name != "wallpaper" || root.self_closing {
        return Err(at(
            root.line,
            root.column,
            "expected <wallpaper> root element",
        ));
    }
    reject_unknown_attributes(
        &root,
        &["version", "background", "panel", "accent", "text", "muted"],
    )?;
    let version = required(&root, "version")?;
    if version.value != "1" {
        return Err(at(version.line, version.column, "version must be '1'"));
    }

    let background = color_attribute(&root, "background")?;
    let panel = color_attribute(&root, "panel")?;
    let accent = color_attribute(&root, "accent")?;
    let text = color_attribute(&root, "text")?;
    let muted = color_attribute(&root, "muted")?;
    let mut children = BTreeMap::new();

    loop {
        parser.skip_misc()?;
        if parser.starts_with("</") {
            let (name, line, column) = parser.parse_end_tag()?;
            if name != "wallpaper" {
                return Err(at(
                    line,
                    column,
                    &format!("expected </wallpaper>, found </{name}>"),
                ));
            }
            break;
        }
        if parser.is_eof() {
            return Err(parser.failure("missing </wallpaper>"));
        }
        if parser.peek() != Some('<') {
            return Err(parser.failure("text nodes are not supported"));
        }
        let child = parser.parse_start_tag()?;
        if !child.self_closing {
            return Err(at(
                child.line,
                child.column,
                "child elements must be self-closing",
            ));
        }
        if !["header", "clock", "calendar", "news"].contains(&child.name.as_str()) {
            return Err(at(
                child.line,
                child.column,
                &format!("unsupported element <{}>", child.name),
            ));
        }
        let name = child.name.clone();
        if children.insert(name.clone(), child).is_some() {
            return Err(at(
                parser.line,
                parser.column,
                &format!("element <{name}> may appear only once"),
            ));
        }
    }

    parser.skip_misc()?;
    if !parser.is_eof() {
        return Err(parser.failure("content after </wallpaper> is not supported"));
    }
    for name in ["header", "clock", "calendar", "news"] {
        if !children.contains_key(name) {
            return Err(at(
                root.line,
                root.column,
                &format!("missing required <{name}> element"),
            ));
        }
    }

    let header = parse_header(children.get("header").expect("required header"))?;
    let clock = parse_clock(children.get("clock").expect("required clock"))?;
    let calendar = parse_calendar(children.get("calendar").expect("required calendar"))?;
    let news = parse_news(children.get("news").expect("required news"))?;
    let layout = Layout {
        background,
        panel,
        accent,
        text,
        muted,
        header,
        clock,
        calendar,
        news,
    };
    if let Err(message) = layout.validate() {
        let location = children
            .values()
            .find(|element| message.contains(element.name.as_str()))
            .unwrap_or(&root);
        return Err(at(location.line, location.column, &message));
    }
    Ok(layout)
}

fn parse_header(element: &XmlElement) -> Result<HeaderLayout, String> {
    reject_unknown_attributes(
        element,
        &["x", "y", "width", "height", "title-size", "subtitle-size"],
    )?;
    Ok(HeaderLayout {
        region: parse_region(element)?,
        title_size: percent_attribute(element, "title-size")?,
        subtitle_size: percent_attribute(element, "subtitle-size")?,
    })
}

fn parse_clock(element: &XmlElement) -> Result<ClockLayout, String> {
    reject_unknown_attributes(
        element,
        &["x", "y", "width", "height", "date-size", "time-size"],
    )?;
    Ok(ClockLayout {
        region: parse_region(element)?,
        date_size: percent_attribute(element, "date-size")?,
        time_size: percent_attribute(element, "time-size")?,
    })
}

fn parse_calendar(element: &XmlElement) -> Result<CalendarLayout, String> {
    reject_unknown_attributes(
        element,
        &[
            "x",
            "y",
            "width",
            "height",
            "current-week-share",
            "future-week-share",
            "week-title-size-current",
            "week-title-size-future",
            "date-size-current",
            "date-size-future",
            "detail-size-current",
            "detail-size-future",
        ],
    )?;
    let current_week_share = percent_attribute(element, "current-week-share")?;
    let future_week_share = optional_percent_attribute(element, "future-week-share")?
        .unwrap_or_else(|| 10_000u32.saturating_sub(current_week_share));
    Ok(CalendarLayout {
        region: parse_region(element)?,
        current_week_share,
        future_week_share,
        week_title_size_current: percent_attribute(element, "week-title-size-current")?,
        week_title_size_future: percent_attribute(element, "week-title-size-future")?,
        date_size_current: percent_attribute(element, "date-size-current")?,
        date_size_future: percent_attribute(element, "date-size-future")?,
        detail_size_current: percent_attribute(element, "detail-size-current")?,
        detail_size_future: percent_attribute(element, "detail-size-future")?,
    })
}

fn parse_news(element: &XmlElement) -> Result<NewsLayout, String> {
    reject_unknown_attributes(
        element,
        &[
            "x",
            "y",
            "width",
            "height",
            "title",
            "font-size",
            "max-items",
        ],
    )?;
    let max_items = required(element, "max-items")?;
    let max_items = max_items.value.parse::<usize>().map_err(|_| {
        at(
            max_items.line,
            max_items.column,
            "max-items must be an integer",
        )
    })?;
    Ok(NewsLayout {
        region: parse_region(element)?,
        title: required(element, "title")?.value.clone(),
        font_size: percent_attribute(element, "font-size")?,
        max_items,
    })
}

fn parse_region(element: &XmlElement) -> Result<Region, String> {
    Ok(Region {
        x: percent_attribute(element, "x")?,
        y: percent_attribute(element, "y")?,
        width: percent_attribute(element, "width")?,
        height: percent_attribute(element, "height")?,
    })
}

fn percent_attribute(element: &XmlElement, name: &str) -> Result<u32, String> {
    let attribute = required(element, name)?;
    parse_percent(&attribute.value)
        .map_err(|message| at(attribute.line, attribute.column, &message))
}

fn optional_percent_attribute(element: &XmlElement, name: &str) -> Result<Option<u32>, String> {
    let Some(attribute) = element.attributes.get(name) else {
        return Ok(None);
    };
    parse_percent(&attribute.value)
        .map(Some)
        .map_err(|message| at(attribute.line, attribute.column, &message))
}

fn color_attribute(element: &XmlElement, name: &str) -> Result<[u8; 3], String> {
    let attribute = required(element, name)?;
    parse_color(&attribute.value).map_err(|message| at(attribute.line, attribute.column, &message))
}

fn required<'a>(element: &'a XmlElement, name: &str) -> Result<&'a Attribute, String> {
    element.attributes.get(name).ok_or_else(|| {
        at(
            element.line,
            element.column,
            &format!("<{}> is missing required attribute '{name}'", element.name),
        )
    })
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

#[derive(Debug)]
struct Attribute {
    value: String,
    line: usize,
    column: usize,
}

#[derive(Debug)]
struct XmlElement {
    name: String,
    attributes: BTreeMap<String, Attribute>,
    line: usize,
    column: usize,
    self_closing: bool,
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
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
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
    use super::parse_source;

    #[test]
    fn bundled_xml_compiles_to_layout_values() {
        let layout = parse_source(include_str!("../layouts/calendar-dashboard.xml"))
            .expect("bundled layout is valid");
        assert_eq!(layout.news.title, "ニュース");
        assert_eq!(layout.calendar.current_week_share, 6_667);
        assert_eq!(layout.calendar.future_week_share, 3_333);
    }

    #[test]
    fn future_week_share_defaults_to_remaining_height_when_omitted() {
        let original = include_str!("../layouts/calendar-dashboard.xml");
        let source = original.replace("      future-week-share=\"33.33%\"\n", "");
        let layout = parse_source(&source).expect("layout without optional share is valid");
        assert_eq!(layout.calendar.future_week_share, 3_333);
    }

    #[test]
    fn current_and_future_shares_cannot_exceed_calendar_height() {
        let original = include_str!("../layouts/calendar-dashboard.xml");
        let source = original.replace(
            "future-week-share=\"33.33%\"",
            "future-week-share=\"60.00%\"",
        );
        let error = parse_source(&source).expect_err("overlapping week bands must fail");
        assert!(error.contains("must total at most 100%"));
    }

    #[test]
    fn unsupported_elements_report_their_source_location() {
        let original = include_str!("../layouts/calendar-dashboard.xml");
        let line = original
            .lines()
            .position(|line| line.contains("<news"))
            .expect("sample has a news element")
            + 1;
        let source = original.replace("<news ", "<widget ");
        let error = parse_source(&source).expect_err("unknown element must fail");
        assert!(error.contains("unsupported element <widget>"));
        assert!(error.contains(&format!("{line}:")));
    }

    #[test]
    fn invalid_region_reports_the_component_source_location() {
        let original = include_str!("../layouts/calendar-dashboard.xml");
        let line = original
            .lines()
            .position(|line| line.contains("<calendar"))
            .expect("sample has a calendar element")
            + 1;
        let source = original.replacen("width=\"95.00%\"", "width=\"99.00%\"", 1);
        let error = parse_source(&source).expect_err("out-of-canvas region must fail");
        assert!(error.contains("calendar must stay within the 100% canvas"));
        assert!(error.contains(&format!("{line}:")));
    }
}
