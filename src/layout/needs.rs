//! What a layout shows, so nothing else is measured or fetched.

use super::template::Scope;
use super::{Layout, NodeKind, Stack, SystemItem};

/// Data the layout draws. Anything not listed here is neither measured on
/// the PC nor fetched from the network.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Needs {
    pub cpu: bool,
    pub memory: bool,
    pub uptime: bool,
    pub drives: Drives,
    /// Bluetooth battery levels.
    pub batteries: bool,
    /// Events from the calendars (`<days>`).
    pub calendar: bool,
    /// The forecast: the days' weather and today's sky.
    pub weather: bool,
    pub news: bool,
}

/// Which fixed drives to measure.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Drives {
    #[default]
    None,
    /// These letters, upper case, sorted.
    Only(Vec<char>),
    All,
}

impl Drives {
    pub fn includes(&self, letter: char) -> bool {
        match self {
            Drives::None => false,
            Drives::Only(letters) => letters.contains(&letter.to_ascii_uppercase()),
            Drives::All => true,
        }
    }

    fn add(&mut self, letters: Option<&[char]>) {
        let Some(letters) = letters else {
            *self = Drives::All;
            return;
        };
        let mut merged = match std::mem::take(self) {
            Drives::All => {
                *self = Drives::All;
                return;
            }
            Drives::None => Vec::new(),
            Drives::Only(existing) => existing,
        };
        merged.extend(letters.iter().map(char::to_ascii_uppercase));
        merged.sort_unstable();
        merged.dedup();
        *self = Drives::Only(merged);
    }
}

impl Needs {
    /// Whether any PC value or battery is shown.
    pub fn sensors(&self) -> bool {
        self.cpu || self.memory || self.uptime || self.drives != Drives::None || self.batteries
    }

    /// The sensor part as one line, kept with cached measurements: a cache
    /// written for other needs is measured again.
    pub fn sensor_key(&self) -> String {
        let mut parts = Vec::new();
        for (on, name) in [
            (self.cpu, "cpu"),
            (self.memory, "memory"),
            (self.uptime, "uptime"),
            (self.batteries, "batteries"),
        ] {
            if on {
                parts.push(name.to_owned());
            }
        }
        match &self.drives {
            Drives::None => {}
            Drives::All => parts.push("drives:*".to_owned()),
            Drives::Only(letters) => {
                parts.push(format!("drives:{}", letters.iter().collect::<String>()))
            }
        }
        parts.join(" ")
    }
}

impl Layout {
    pub fn needs(&self) -> Needs {
        let mut needs = Needs::default();
        collect(&self.root, &mut needs);
        needs
    }
}

fn collect(stack: &Stack, needs: &mut Needs) {
    for node in &stack.children {
        match &node.kind {
            NodeKind::Stack(inner) => collect(inner, needs),
            NodeKind::Spacer => {}
            NodeKind::Component(component) => match &component.scope {
                Scope::Days(_) => {
                    needs.calendar = true;
                    needs.weather = true;
                }
                Scope::Clock => {}
                Scope::System(system) => {
                    for item in &system.items {
                        match item {
                            SystemItem::Cpu => needs.cpu = true,
                            SystemItem::Memory => needs.memory = true,
                            SystemItem::Uptime => needs.uptime = true,
                            SystemItem::Disks => needs.drives.add(system.drives.as_deref()),
                        }
                    }
                }
                Scope::Battery(_) => needs.batteries = true,
                Scope::Sky(_) => needs.weather = true,
                Scope::News => needs.news = true,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::source::parse_source;

    fn needs_of(body: &str) -> Needs {
        let source = format!(
            r##"<wallpaper version="2" background="#000000" panel="#111111" accent="#22FF22"
    text="#EEEEEE" muted="#888888" saturday="#3333FF" holiday="#FF3333"
    padding="1%" gap="1%">{body}</wallpaper>"##
        );
        parse_source(&source).expect("layout").needs()
    }

    #[test]
    fn a_layout_without_data_needs_nothing() {
        let needs = needs_of(r#"<clock style="pixel" date-size="2%" time-size="8%"/>"#);
        assert_eq!(needs, Needs::default());
        assert!(!needs.sensors());
        assert_eq!(needs.sensor_key(), "");
    }

    #[test]
    fn only_the_listed_system_items_are_needed() {
        let needs = needs_of(r#"<system font-size="2%" items="cpu uptime"/>"#);
        assert!(needs.cpu && needs.uptime);
        assert!(!needs.memory && !needs.batteries);
        assert_eq!(needs.drives, Drives::None);
        assert_eq!(needs.sensor_key(), "cpu uptime");
    }

    #[test]
    fn drives_are_limited_to_the_listed_letters() {
        let needs = needs_of(r#"<system font-size="2%" items="disks" drives="D C"/>"#);
        assert_eq!(needs.drives, Drives::Only(vec!['C', 'D']));
        assert!(needs.drives.includes('c') && !needs.drives.includes('E'));
        assert_eq!(needs.sensor_key(), "drives:CD");
        let every = needs_of(
            r#"<row><system font-size="2%" items="disks" drives="C"/><system font-size="2%" items="disks"/></row>"#,
        );
        assert_eq!(every.drives, Drives::All);
    }

    #[test]
    fn components_name_what_they_draw() {
        let needs =
            needs_of(r#"<row><battery font-size="2%"/><sky title="t" font-size="2%"/></row>"#);
        assert!(needs.batteries && needs.weather);
        assert!(!needs.calendar && !needs.news && !needs.cpu);
        let needs = needs_of(
            r#"<column><week offset="0" date-size="2%" detail-size="1%"/><news title="n" font-size="2%" max-items="5" columns="1"/></column>"#,
        );
        assert!(needs.calendar && needs.weather && needs.news);
        assert!(!needs.sensors());
    }

    #[test]
    fn the_bundled_layout_needs_everything() {
        let source = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/layouts/calendar-dashboard.xml"
        ))
        .expect("bundled layout");
        let needs = parse_source(&source).expect("layout").needs();
        assert!(needs.cpu && needs.memory && needs.uptime && needs.batteries);
        assert!(needs.calendar && needs.weather && needs.news);
        assert_ne!(needs.drives, Drives::None);
    }
}
