//! What kind of device each Bluetooth battery belongs to.
//!
//! Windows usually knows the kind (the device container's category, such as
//! `Input.Keyboard`). Devices it cannot classify can be named in
//! `bluetooth-devices.ini`, which also lets the user hide a device.

use std::error::Error;
use std::fs;
use std::path::Path;

type AppResult<T> = Result<T, Box<dyn Error>>;

pub const DEFAULT_DEVICES_FILE: &str = "bluetooth-devices.ini";

/// Kinds drawn with their own icon, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceKind {
    Keyboard,
    Mouse,
    Headphones,
    Gamepad,
    Other,
}

impl DeviceKind {
    pub fn key(self) -> &'static str {
        match self {
            DeviceKind::Keyboard => "keyboard",
            DeviceKind::Mouse => "mouse",
            DeviceKind::Headphones => "headphones",
            DeviceKind::Gamepad => "gamepad",
            DeviceKind::Other => "other",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        [
            DeviceKind::Keyboard,
            DeviceKind::Mouse,
            DeviceKind::Headphones,
            DeviceKind::Gamepad,
            DeviceKind::Other,
        ]
        .into_iter()
        .find(|kind| kind.key() == key)
    }
}

/// Kind from what Windows reports: the container categories first, then the
/// Bluetooth service in the device instance ID (classic audio profiles).
pub fn kind_from_system(categories: &[String], instance_id: &str) -> DeviceKind {
    for category in categories {
        let category = category.to_ascii_lowercase();
        let kind = if category.starts_with("input.keyboard") {
            Some(DeviceKind::Keyboard)
        } else if category.starts_with("input.mouse")
            || category.starts_with("input.trackball")
            || category.starts_with("input.touchpad")
        {
            Some(DeviceKind::Mouse)
        } else if category.starts_with("input.gam") || category.starts_with("input.joystick") {
            Some(DeviceKind::Gamepad)
        } else if category.starts_with("audio.") || category.starts_with("multimedia.head") {
            Some(DeviceKind::Headphones)
        } else {
            None
        };
        if let Some(kind) = kind {
            return kind;
        }
    }
    // Classic Bluetooth audio profiles: headset, audio sink, AVRCP, hands-free.
    const AUDIO_SERVICES: [&str; 6] = [
        "{00001108-",
        "{0000110B-",
        "{0000110C-",
        "{0000110E-",
        "{0000111E-",
        "{00001131-",
    ];
    let instance_id = instance_id.to_ascii_uppercase();
    if AUDIO_SERVICES
        .iter()
        .any(|service| instance_id.contains(service))
    {
        return DeviceKind::Headphones;
    }
    DeviceKind::Other
}

/// What the settings file says about a device whose name starts with `prefix`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRule {
    pub prefix: String,
    /// `None` hides the device.
    pub kind: Option<DeviceKind>,
}

/// Reads `name prefix = kind` lines. A missing file means no rules.
pub fn read_rules(path: &Path) -> AppResult<Vec<DeviceRule>> {
    match fs::read_to_string(path) {
        Ok(content) => {
            parse_rules(&content).map_err(|message| format!("{}: {message}", path.display()).into())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(format!("cannot read {}: {error}", path.display()).into()),
    }
}

fn parse_rules(content: &str) -> Result<Vec<DeviceRule>, String> {
    let mut rules = Vec::new();
    for (index, line) in content.lines().enumerate() {
        let line_number = index + 1;
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (prefix, kind) = line
            .rsplit_once('=')
            .ok_or_else(|| format!("{line_number}: expected 'device name = kind'"))?;
        let prefix = prefix.trim();
        let kind = kind.trim().to_ascii_lowercase();
        if prefix.is_empty() {
            return Err(format!("{line_number}: device name is empty"));
        }
        let kind = match kind.as_str() {
            "hide" => None,
            key => Some(DeviceKind::from_key(key).ok_or_else(|| {
                format!(
                    "{line_number}: unknown kind '{key}' \
                     (use keyboard, mouse, headphones, gamepad, other or hide)"
                )
            })?),
        };
        rules.push(DeviceRule {
            prefix: prefix.to_owned(),
            kind,
        });
    }
    Ok(rules)
}

/// The rule with the longest matching name prefix (case-insensitive), if any.
pub fn matching_rule<'a>(rules: &'a [DeviceRule], name: &str) -> Option<&'a DeviceRule> {
    let name = name.to_lowercase();
    rules
        .iter()
        .filter(|rule| name.starts_with(&rule.prefix.to_lowercase()))
        .max_by_key(|rule| rule.prefix.chars().count())
}

#[cfg(test)]
mod tests {
    use super::{kind_from_system, matching_rule, parse_rules, DeviceKind};

    fn categories(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn windows_categories_and_audio_services_give_the_kind() {
        let le = "BTHLE\\DEV_C9601D3392C0\\B&1";
        assert_eq!(
            kind_from_system(&categories(&["Input.Keyboard"]), le),
            DeviceKind::Keyboard
        );
        assert_eq!(
            kind_from_system(&categories(&["Unknown", "Input.Mouse"]), le),
            DeviceKind::Mouse
        );
        assert_eq!(
            kind_from_system(&categories(&["Audio.Headphone"]), le),
            DeviceKind::Headphones
        );
        assert_eq!(
            kind_from_system(
                &[],
                "BTHENUM\\{0000111E-0000-1000-8000-00805F9B34FB}_VID&0001"
            ),
            DeviceKind::Headphones
        );
        assert_eq!(
            kind_from_system(&categories(&["Unknown"]), le),
            DeviceKind::Other
        );
    }

    #[test]
    fn rules_match_the_longest_prefix_and_can_hide() {
        let rules = parse_rules(
            "# comment\nNode 75 = keyboard\nLE_ATH = headphones\nLE_ATH-M50xBT2 Hands-Free = hide\n",
        )
        .unwrap();
        assert_eq!(
            matching_rule(&rules, "node 75 HP JIS-1").unwrap().kind,
            Some(DeviceKind::Keyboard)
        );
        assert_eq!(
            matching_rule(&rules, "LE_ATH-M50xBT2").unwrap().kind,
            Some(DeviceKind::Headphones)
        );
        assert_eq!(
            matching_rule(&rules, "LE_ATH-M50xBT2 Hands-Free AG")
                .unwrap()
                .kind,
            None
        );
        assert!(matching_rule(&rules, "MX Master 3S").is_none());
    }

    #[test]
    fn rules_reject_unknown_kinds_and_missing_separators() {
        assert!(parse_rules("Node 75 = toaster")
            .unwrap_err()
            .contains("unknown kind 'toaster'"));
        assert!(parse_rules("Node 75")
            .unwrap_err()
            .contains("expected 'device name = kind'"));
    }
}
