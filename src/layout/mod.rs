//! Layout tree: nested rows/columns whose children share space by weight.
//!
//! All lengths (gap, padding, font sizes) are basis points (1/100 %) of the
//! canvas height, so spacing stays visually uniform in both directions.

pub mod compiled;
pub mod source;
pub mod template;

pub use crate::calendar::WeekStart;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub background: [u8; 3],
    pub panel: [u8; 3],
    pub accent: [u8; 3],
    pub text: [u8; 3],
    pub muted: [u8; 3],
    /// Date color for Saturdays.
    pub saturday: [u8; 3],
    /// Date color for Sundays and national holidays.
    pub holiday: [u8; 3],
    /// Caution color: a busy PC, a half-empty battery, old data.
    pub warning: [u8; 3],
    /// Alarm color: a very busy PC, a nearly empty battery.
    pub critical: [u8; 3],
    /// Typeface for text. The bundled DotGothic16 or an installed font.
    pub font: String,
    /// Space between a component's edge and its contents. `None` keeps the
    /// built-in 1% of the height, between 4 and 10 pixels.
    pub inner_padding: Option<u32>,
    /// The first day of each calendar week.
    pub week_start: WeekStart,
    /// Colors of the weather icons and the moon.
    pub icons: IconColors,
    /// The `<wallpaper>` element itself, always a column.
    pub root: Stack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconColors {
    pub sun: [u8; 3],
    pub cloud: [u8; 3],
    /// The darker cloud behind rain, snow and thunder.
    pub dark_cloud: [u8; 3],
    pub rain: [u8; 3],
    pub snow: [u8; 3],
    pub fog: [u8; 3],
    pub moon: [u8; 3],
}

impl Default for IconColors {
    fn default() -> Self {
        IconColors {
            sun: [250, 196, 72],
            cloud: [206, 216, 230],
            dark_cloud: [150, 162, 180],
            rain: [104, 168, 245],
            snow: [240, 246, 255],
            fog: [170, 182, 198],
            moon: [242, 228, 178],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Row,
    Column,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stack {
    pub direction: Direction,
    pub gap: u32,
    pub padding: u32,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub weight: u32,
    pub kind: NodeKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKind {
    Stack(Stack),
    Spacer,
    Battery(BatteryLayout),
    Clock(ClockLayout),
    Week(WeekLayout),
    News(NewsLayout),
    Sky(SkyLayout),
    System(SystemLayout),
    /// Days of a week drawn from a cell written in the layout.
    Days(template::DaysLayout),
}

/// Today's rain chance, sunrise and sunset, and the moon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkyLayout {
    pub title: String,
    pub font_size: u32,
    /// Rain chance (percent) from which it is shown in the Saturday blue.
    pub rain_highlight_at: u8,
    pub rain_label: String,
    pub sunrise_label: String,
    pub sunset_label: String,
    /// Names for the moon's age, from new moon round to the waning crescent.
    pub moon_names: [String; MOON_PHASES],
}

/// Moon ages (days) at which each of the names ends; the last runs to the
/// next new moon.
pub const MOON_PHASE_ENDS: [f64; MOON_PHASES - 1] = [1.5, 5.0, 9.0, 13.5, 16.0, 17.0, 20.5, 24.5];
pub const MOON_PHASES: usize = 9;
pub const DEFAULT_MOON_NAMES: [&str; MOON_PHASES] = [
    "新月",
    "三日月",
    "上弦の月",
    "十三夜",
    "満月",
    "十六夜",
    "寝待月",
    "下弦の月",
    "有明月",
];

/// This PC: CPU, memory, drives and uptime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemLayout {
    pub font_size: u32,
    /// Load (percent) from which a gauge turns to the warning color.
    pub warning_at: u8,
    /// Load (percent) from which a gauge turns to the critical color.
    pub critical_at: u8,
    /// What is shown, in order.
    pub items: Vec<SystemItem>,
    /// Drive letters to show; `None` shows every fixed drive.
    pub drives: Option<Vec<char>>,
    pub cpu_label: String,
    pub memory_label: String,
    /// `{drive}` becomes the drive letter.
    pub disk_label: String,
    pub uptime_label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemItem {
    Cpu,
    Memory,
    Disks,
    Uptime,
}

impl SystemItem {
    pub const ALL: [SystemItem; 4] = [
        SystemItem::Cpu,
        SystemItem::Memory,
        SystemItem::Disks,
        SystemItem::Uptime,
    ];

    pub fn key(self) -> &'static str {
        match self {
            SystemItem::Cpu => "cpu",
            SystemItem::Memory => "memory",
            SystemItem::Disks => "disks",
            SystemItem::Uptime => "uptime",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatteryLayout {
    pub font_size: u32,
    /// Level (percent) at or below which the battery shows the warning color.
    pub warning_at: u8,
    /// Level (percent) at or below which the battery shows the critical color.
    pub critical_at: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockLayout {
    pub style: ClockStyle,
    pub date_size: u32,
    pub time_size: u32,
    /// Template: {yyyy} {yy} {M} {MM} {d} {dd} {ddd} (weekday name).
    pub date_format: String,
    /// Template: {H} {HH} (24-hour), {h} {hh} (12-hour), {mm}, {ampm}.
    pub time_format: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockStyle {
    /// 5x7 bitmap digits.
    Pixel,
    /// Thin, smooth system-font digits.
    Thin,
}

impl ClockStyle {
    pub fn key(self) -> &'static str {
        match self {
            ClockStyle::Pixel => "pixel",
            ClockStyle::Thin => "thin",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeekLayout {
    /// 0 = this week, 1 = next week, 2 = the week after.
    pub offset: u8,
    /// First day within the week (zero-based, relative to week-start).
    pub day_offset: u8,
    /// Number of consecutive days to place in this region.
    pub day_count: u8,
    pub date_size: u32,
    pub detail_size: u32,
    pub max_events: u8,
    /// Temperatures and icon in the bottom-right corner of each day.
    pub show_weather: bool,
    /// Text size the weather corner is scaled from.
    pub weather_size: u32,
    /// Last line when not every event fits; `{n}` becomes the count left.
    pub more_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsLayout {
    pub title: String,
    pub font_size: u32,
    pub max_items: usize,
    /// Headlines fill columns top to bottom, then left to right.
    pub columns: u8,
    /// Shown when there are no headlines.
    pub empty_text: String,
    /// Added to the title when the data is old.
    pub stale_text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRegion {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// A drawable component with the pixel region the tree assigned to it.
#[derive(Debug, Clone, Copy)]
pub struct Placed<'a> {
    pub kind: &'a NodeKind,
    pub region: PixelRegion,
}

impl Layout {
    /// Splits the canvas into component regions. Fails when padding and gaps
    /// leave a child without at least one pixel.
    pub fn resolve(&self, width: u32, height: u32) -> Result<Vec<Placed<'_>>, String> {
        let canvas = PixelRegion {
            x: 0,
            y: 0,
            width: width as i32,
            height: height as i32,
        };
        let mut placed = Vec::new();
        place(&self.root, canvas, height, "wallpaper", &mut placed)?;
        Ok(placed)
    }
}

fn place<'a>(
    stack: &'a Stack,
    region: PixelRegion,
    canvas_height: u32,
    path: &str,
    placed: &mut Vec<Placed<'a>>,
) -> Result<(), String> {
    if stack.children.is_empty() {
        return Ok(());
    }
    let padding = length_pixels(stack.padding, canvas_height);
    let gap = length_pixels(stack.gap, canvas_height);
    let inner = PixelRegion {
        x: region.x + padding,
        y: region.y + padding,
        width: region.width - padding * 2,
        height: region.height - padding * 2,
    };
    let count = stack.children.len() as i32;
    let main = match stack.direction {
        Direction::Row => inner.width,
        Direction::Column => inner.height,
    };
    let available = main - gap * (count - 1);
    if inner.width < 1 || inner.height < 1 || available < count {
        return Err(format!(
            "{path}: padding and gap leave no room for its {count} child element(s)"
        ));
    }

    let total_weight: u64 = stack
        .children
        .iter()
        .map(|child| u64::from(child.weight))
        .sum();
    let mut cumulative_weight = 0u64;
    let mut start = 0i32;
    for (index, child) in stack.children.iter().enumerate() {
        cumulative_weight += u64::from(child.weight);
        // Cumulative rounding keeps the total exact and the ratios stable.
        let end = ((available as u64 * cumulative_weight + total_weight / 2) / total_weight) as i32;
        let size = end - start;
        let child_path = format!("{path} > {}[{}]", child.kind.element_name(), index + 1);
        if size < 1 {
            return Err(format!("{child_path}: weight leaves no room at this size"));
        }
        let offset = start + gap * index as i32;
        let child_region = match stack.direction {
            Direction::Row => PixelRegion {
                x: inner.x + offset,
                y: inner.y,
                width: size,
                height: inner.height,
            },
            Direction::Column => PixelRegion {
                x: inner.x,
                y: inner.y + offset,
                width: inner.width,
                height: size,
            },
        };
        match &child.kind {
            NodeKind::Stack(child_stack) => place(
                child_stack,
                child_region,
                canvas_height,
                &child_path,
                placed,
            )?,
            NodeKind::Spacer => {}
            kind => placed.push(Placed {
                kind,
                region: child_region,
            }),
        }
        start = end;
    }
    Ok(())
}

impl NodeKind {
    pub fn element_name(&self) -> &'static str {
        match self {
            NodeKind::Stack(stack) => match stack.direction {
                Direction::Row => "row",
                Direction::Column => "column",
            },
            NodeKind::Spacer => "spacer",
            NodeKind::Battery(_) => "battery",
            NodeKind::Clock(_) => "clock",
            NodeKind::Week(_) => "week",
            NodeKind::News(_) => "news",
            NodeKind::Sky(_) => "sky",
            NodeKind::System(_) => "system",
            NodeKind::Days(_) => "days",
        }
    }
}

/// Fills `{name}` placeholders in a text from the layout. A name not in
/// `values` is an error, so a typo is caught when the layout is read.
pub fn fill_template(template: &str, values: &[(&str, &str)]) -> Result<String, String> {
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        output.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after
            .find('}')
            .ok_or_else(|| format!("'{template}' has a '{{' without '}}'"))?;
        let name = &after[..end];
        let value = values
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| *value)
            .ok_or_else(|| {
                let known = values
                    .iter()
                    .map(|(key, _)| format!("{{{key}}}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                format!("'{template}' uses {{{name}}}; it may use {known}")
            })?;
        output.push_str(value);
        rest = &after[end + 1..];
    }
    if rest.contains('}') {
        return Err(format!("'{template}' has a '}}' without '{{'"));
    }
    output.push_str(rest);
    Ok(output)
}

/// Converts a length in basis points of the canvas height to pixels.
pub fn length_pixels(value: u32, canvas_height: u32) -> i32 {
    ((u64::from(value) * u64::from(canvas_height) + 5_000) / 10_000) as i32
}

pub fn parse_percent(value: &str) -> Result<u32, String> {
    let value = value.trim();
    let number = value
        .strip_suffix('%')
        .ok_or_else(|| format!("'{value}' must end with '%'"))?;
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    if whole.is_empty()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || fraction.len() > 2
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(format!(
            "'{value}' must be a percentage with up to 2 decimals"
        ));
    }
    let whole = whole
        .parse::<u32>()
        .map_err(|_| format!("'{value}' is outside the percentage range"))?;
    let fraction = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<u32>().unwrap_or_default() * 10,
        _ => fraction.parse::<u32>().unwrap_or_default(),
    };
    let basis_points = whole
        .checked_mul(100)
        .and_then(|result| result.checked_add(fraction))
        .ok_or_else(|| format!("'{value}' is outside the percentage range"))?;
    if basis_points > 10_000 {
        return Err(format!("'{value}' must be between 0% and 100%"));
    }
    Ok(basis_points)
}

pub fn format_percent(value: u32) -> String {
    format!("{}.{:02}%", value / 100, value % 100)
}

pub fn parse_color(value: &str) -> Result<[u8; 3], String> {
    let bytes = value.as_bytes();
    if bytes.len() != 7 || bytes[0] != b'#' {
        return Err(format!("'{value}' must use #RRGGBB format"));
    }
    let Some(red) = hex_pair(bytes[1], bytes[2]) else {
        return Err(format!("'{value}' must use #RRGGBB format"));
    };
    let Some(green) = hex_pair(bytes[3], bytes[4]) else {
        return Err(format!("'{value}' must use #RRGGBB format"));
    };
    let Some(blue) = hex_pair(bytes[5], bytes[6]) else {
        return Err(format!("'{value}' must use #RRGGBB format"));
    };
    Ok([red, green, blue])
}

pub fn color_string(color: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2])
}

fn hex_pair(high: u8, low: u8) -> Option<u8> {
    fn value(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }
    Some((value(high)? << 4) | value(low)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(weight: u32, offset: u8) -> Node {
        Node {
            weight,
            kind: NodeKind::Week(WeekLayout {
                offset,
                day_offset: 0,
                day_count: 7,
                date_size: 150,
                detail_size: 100,
                max_events: 1,
                show_weather: offset < 2,
                weather_size: 100,
                more_text: "ほか{n}件".to_owned(),
            }),
        }
    }

    fn layout(root: Stack) -> Layout {
        Layout {
            background: [0; 3],
            panel: [0; 3],
            accent: [0; 3],
            text: [0; 3],
            muted: [0; 3],
            saturday: [0; 3],
            holiday: [0; 3],
            warning: [0; 3],
            critical: [0; 3],
            font: "DotGothic16".to_owned(),
            inner_padding: None,
            week_start: WeekStart::Sunday,
            icons: IconColors::default(),
            root,
        }
    }

    #[test]
    fn column_weights_split_height_exactly() {
        let layout = layout(Stack {
            direction: Direction::Column,
            gap: 0,
            padding: 0,
            children: vec![leaf(1, 0), leaf(2, 1), leaf(1, 2), leaf(2, 0)],
        });
        let placed = layout.resolve(1_920, 1_080).expect("fits");
        let heights: Vec<_> = placed.iter().map(|item| item.region.height).collect();
        assert_eq!(heights, vec![180, 360, 180, 360]);
        assert_eq!(placed[3].region.y + placed[3].region.height, 1_080);
        assert!(placed.iter().all(|item| item.region.width == 1_920));
    }

    #[test]
    fn padding_and_gap_are_removed_before_weights_apply() {
        let layout = layout(Stack {
            direction: Direction::Row,
            gap: 100,
            padding: 200,
            children: vec![leaf(1, 1), leaf(1, 2)],
        });
        // At 1000 px high: padding 20 px, gap 10 px.
        let placed = layout.resolve(1_030, 1_000).expect("fits");
        let first = placed[0].region;
        let second = placed[1].region;
        assert_eq!(
            (first.x, first.y, first.width, first.height),
            (20, 20, 490, 960)
        );
        assert_eq!((second.x, second.width), (520, 490));
    }

    #[test]
    fn nested_stacks_place_leaves_inside_their_parent() {
        let row = Node {
            weight: 1,
            kind: NodeKind::Stack(Stack {
                direction: Direction::Row,
                gap: 0,
                padding: 0,
                children: vec![leaf(1, 1), leaf(3, 2)],
            }),
        };
        let layout = layout(Stack {
            direction: Direction::Column,
            gap: 0,
            padding: 0,
            children: vec![
                Node {
                    weight: 1,
                    kind: NodeKind::Spacer,
                },
                row,
            ],
        });
        let placed = layout.resolve(400, 200).expect("fits");
        assert_eq!(placed.len(), 2, "spacers are not drawn");
        assert_eq!(
            placed[0].region,
            PixelRegion {
                x: 0,
                y: 100,
                width: 100,
                height: 100
            }
        );
        assert_eq!(
            placed[1].region,
            PixelRegion {
                x: 100,
                y: 100,
                width: 300,
                height: 100
            }
        );
    }

    #[test]
    fn oversized_padding_reports_the_element_path() {
        let layout = layout(Stack {
            direction: Direction::Column,
            gap: 0,
            padding: 0,
            children: vec![Node {
                weight: 1,
                kind: NodeKind::Stack(Stack {
                    direction: Direction::Row,
                    gap: 0,
                    padding: 5_000,
                    children: vec![leaf(1, 0)],
                }),
            }],
        });
        let error = layout.resolve(100, 100).expect_err("no room");
        assert!(error.contains("wallpaper > row[1]"), "{error}");
    }

    #[test]
    fn percentages_round_trip_to_basis_points() {
        let value = parse_percent("2.5%").expect("valid percentage");
        assert_eq!(value, 250);
        assert_eq!(format_percent(value), "2.50%");
        assert!(parse_percent("100.01%").is_err());
        assert!(parse_percent("1.234%").is_err());
    }

    #[test]
    fn colors_use_rgb_hex() {
        assert_eq!(parse_color("#55C2A3").expect("valid color"), [85, 194, 163]);
        assert!(parse_color("55C2A3").is_err());
    }
}
