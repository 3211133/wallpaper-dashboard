//! Reads battery percentages that Windows has received from connected Bluetooth devices.
//!
//! Some devices do not report battery data to Windows. Those devices simply do not appear in
//! this list; this module does not connect to or poll the Bluetooth radio directly.

use crate::devices::{kind_from_system, matching_rule, DeviceKind, DeviceRule};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothBattery {
    pub name: String,
    pub percent: u8,
    pub kind: DeviceKind,
}

const DEVPROP_TYPE_BYTE: u32 = 0x0003;
const DEVPROP_TYPE_STRING_LIST: u32 = 0x2012;

/// Splits a REG_MULTI_SZ style UTF-16 list (as raw bytes) into strings.
fn string_list_from_property(property_type: u32, value: &[u8]) -> Vec<String> {
    if property_type != DEVPROP_TYPE_STRING_LIST {
        return Vec::new();
    }
    let units: Vec<u16> = value
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect();
    units
        .split(|unit| *unit == 0)
        .filter(|part| !part.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

/// A device as Windows reports it, before the user's rules are applied.
struct ReportedDevice {
    name: String,
    percent: u8,
    categories: Vec<String>,
    instance_id: String,
    container: Option<Vec<u8>>,
}

/// Applies the rules, drops hidden devices and keeps one entry per device
/// container (a headset can appear once per Bluetooth profile).
fn classify(devices: Vec<ReportedDevice>, rules: &[DeviceRule]) -> Vec<BluetoothBattery> {
    let mut seen_containers = Vec::new();
    let mut batteries = Vec::new();
    for device in devices {
        let kind = match matching_rule(rules, &device.name) {
            Some(rule) => match rule.kind {
                Some(kind) => kind,
                None => continue,
            },
            None => kind_from_system(&device.categories, &device.instance_id),
        };
        if let Some(container) = device.container {
            if seen_containers.contains(&container) {
                continue;
            }
            seen_containers.push(container);
        }
        batteries.push(BluetoothBattery {
            name: device.name,
            percent: device.percent,
            kind,
        });
    }
    batteries.sort_by(|left, right| {
        left.kind
            .cmp(&right.kind)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    batteries
}

fn battery_percent_from_property(property_type: u32, value: &[u8]) -> Option<u8> {
    if property_type != DEVPROP_TYPE_BYTE || value.len() != 1 || value[0] > 100 {
        return None;
    }
    Some(value[0])
}

pub fn read_connected_batteries(rules: &[DeviceRule]) -> Vec<BluetoothBattery> {
    #[cfg(windows)]
    {
        classify(windows::read_connected_devices(), rules)
    }

    #[cfg(not(windows))]
    {
        let _ = rules;
        Vec::new()
    }
}

#[cfg(windows)]
mod windows {
    use super::{battery_percent_from_property, string_list_from_property, ReportedDevice};
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr;

    const DIGCF_PRESENT: u32 = 0x0000_0002;
    const DIGCF_ALLCLASSES: u32 = 0x0000_0004;
    const SPDRP_FRIENDLYNAME: u32 = 0x0000_000c;
    const SPDRP_DEVICEDESC: u32 = 0x0000_0000;
    const DN_DEVICE_DISCONNECTED: u32 = 0x0200_0000;
    const CR_SUCCESS: u32 = 0;

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct DevPropKey {
        format_id: Guid,
        property_id: u32,
    }

    // Windows' Bluetooth stack stores the reported battery percentage under this PnP property.
    // It is not named in the Windows SDK headers, so keep the GUID and PID together here.
    const BLUETOOTH_BATTERY_LEVEL: DevPropKey = DevPropKey {
        format_id: Guid {
            data1: 0x104e_a319,
            data2: 0x6ee2,
            data3: 0x4701,
            data4: [0xbd, 0x47, 0x8d, 0xdb, 0xf4, 0x25, 0xbb, 0xe5],
        },
        property_id: 2,
    };

    // DEVPKEY_DeviceContainer_Category: string list such as "Input.Keyboard".
    const CONTAINER_CATEGORY: DevPropKey = DevPropKey {
        format_id: Guid {
            data1: 0x78c3_4fc8,
            data2: 0x104a,
            data3: 0x4aca,
            data4: [0x9e, 0xa4, 0x52, 0x4d, 0x52, 0x99, 0x6e, 0x57],
        },
        property_id: 90,
    };

    // DEVPKEY_Device_ContainerId: one GUID per physical device.
    const CONTAINER_ID: DevPropKey = DevPropKey {
        format_id: Guid {
            data1: 0x8c7e_d206,
            data2: 0x3f8a,
            data3: 0x4827,
            data4: [0xb3, 0xab, 0xae, 0x9e, 0x1f, 0xae, 0xfc, 0x6c],
        },
        property_id: 2,
    };

    #[repr(C)]
    struct DeviceInfoData {
        cb_size: u32,
        class_guid: Guid,
        dev_inst: u32,
        reserved: *mut c_void,
    }

    #[link(name = "setupapi")]
    unsafe extern "system" {
        fn SetupDiGetClassDevsW(
            class_guid: *const Guid,
            enumerator: *const u16,
            parent: *mut c_void,
            flags: u32,
        ) -> *mut c_void;
        fn SetupDiEnumDeviceInfo(
            device_info_set: *mut c_void,
            member_index: u32,
            device_info_data: *mut DeviceInfoData,
        ) -> i32;
        fn SetupDiGetDeviceInstanceIdW(
            device_info_set: *mut c_void,
            device_info_data: *mut DeviceInfoData,
            device_instance_id: *mut u16,
            device_instance_id_size: u32,
            required_size: *mut u32,
        ) -> i32;
        fn SetupDiGetDevicePropertyW(
            device_info_set: *mut c_void,
            device_info_data: *mut DeviceInfoData,
            property_key: *const DevPropKey,
            property_type: *mut u32,
            property_buffer: *mut u8,
            property_buffer_size: u32,
            required_size: *mut u32,
            flags: u32,
        ) -> i32;
        fn SetupDiGetDeviceRegistryPropertyW(
            device_info_set: *mut c_void,
            device_info_data: *mut DeviceInfoData,
            property: u32,
            property_reg_data_type: *mut u32,
            property_buffer: *mut u8,
            property_buffer_size: u32,
            required_size: *mut u32,
        ) -> i32;
        fn SetupDiDestroyDeviceInfoList(device_info_set: *mut c_void) -> i32;
    }

    #[link(name = "cfgmgr32")]
    unsafe extern "system" {
        fn CM_Get_DevNode_Status(
            status: *mut u32,
            problem_number: *mut u32,
            device_instance: u32,
            flags: u32,
        ) -> u32;
    }

    struct DeviceInfoSet(*mut c_void);

    impl Drop for DeviceInfoSet {
        fn drop(&mut self) {
            // SAFETY: this handle is returned by SetupDiGetClassDevsW and owned by this wrapper.
            unsafe { SetupDiDestroyDeviceInfoList(self.0) };
        }
    }

    pub(super) fn read_connected_devices() -> Vec<ReportedDevice> {
        // SAFETY: null filters request the local machine's present device instances.
        let handle = unsafe {
            SetupDiGetClassDevsW(
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                DIGCF_PRESENT | DIGCF_ALLCLASSES,
            )
        };
        if handle == (-1isize) as *mut c_void {
            return Vec::new();
        }
        let device_info_set = DeviceInfoSet(handle);
        let mut devices = Vec::new();
        let mut index = 0;

        loop {
            let mut device = DeviceInfoData {
                cb_size: size_of::<DeviceInfoData>() as u32,
                class_guid: Guid {
                    data1: 0,
                    data2: 0,
                    data3: 0,
                    data4: [0; 8],
                },
                dev_inst: 0,
                reserved: ptr::null_mut(),
            };

            // SAFETY: the device info set is valid and `device` has the required ABI size.
            let found = unsafe { SetupDiEnumDeviceInfo(device_info_set.0, index, &mut device) };
            if found == 0 {
                break;
            }
            index += 1;

            let Some(instance_id) = device_instance_id(device_info_set.0, &mut device) else {
                continue;
            };
            if !instance_id.to_ascii_uppercase().starts_with("BTH") {
                continue;
            }

            let mut status = 0;
            let mut problem = 0;
            // SAFETY: `dev_inst` came from this device info set; output pointers are valid.
            let status_result =
                unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, device.dev_inst, 0) };
            if status_result != CR_SUCCESS || status & DN_DEVICE_DISCONNECTED != 0 {
                continue;
            }

            let Some(percent) = battery_percent(device_info_set.0, &mut device) else {
                continue;
            };
            let Some(name) = friendly_name(device_info_set.0, &mut device) else {
                continue;
            };
            if name.trim().is_empty() {
                continue;
            }
            let categories = property_bytes(device_info_set.0, &mut device, &CONTAINER_CATEGORY)
                .map(|(property_type, value)| string_list_from_property(property_type, &value))
                .unwrap_or_default();
            let container = property_bytes(device_info_set.0, &mut device, &CONTAINER_ID)
                .map(|(_, value)| value);
            devices.push(ReportedDevice {
                name,
                percent,
                categories,
                instance_id,
                container,
            });
        }
        devices
    }

    fn property_bytes(
        device_info_set: *mut c_void,
        device: &mut DeviceInfoData,
        key: &DevPropKey,
    ) -> Option<(u32, Vec<u8>)> {
        let mut property_type = 0;
        let mut value = vec![0u8; 1024];
        let mut required_size = 0;
        // SAFETY: the key is a static DEVPROPKEY and the output buffer size is passed in bytes.
        let ok = unsafe {
            SetupDiGetDevicePropertyW(
                device_info_set,
                device,
                key,
                &mut property_type,
                value.as_mut_ptr(),
                value.len() as u32,
                &mut required_size,
                0,
            )
        };
        if ok == 0 {
            return None;
        }
        value.truncate(required_size as usize);
        Some((property_type, value))
    }

    fn device_instance_id(
        device_info_set: *mut c_void,
        device: &mut DeviceInfoData,
    ) -> Option<String> {
        let mut buffer = vec![0u16; 512];
        let mut required_size = 0;
        // SAFETY: buffer is writable and its size is passed in UTF-16 code units.
        let ok = unsafe {
            SetupDiGetDeviceInstanceIdW(
                device_info_set,
                device,
                buffer.as_mut_ptr(),
                buffer.len() as u32,
                &mut required_size,
            )
        };
        if ok == 0 {
            return None;
        }
        let end = buffer
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..end]))
    }

    fn battery_percent(device_info_set: *mut c_void, device: &mut DeviceInfoData) -> Option<u8> {
        let mut property_type = 0;
        let mut value = [0u8; 1];
        let mut required_size = 0;
        // SAFETY: the property key is a static DEVPROPKEY and the one-byte output buffer is valid.
        let ok = unsafe {
            SetupDiGetDevicePropertyW(
                device_info_set,
                device,
                &BLUETOOTH_BATTERY_LEVEL,
                &mut property_type,
                value.as_mut_ptr(),
                value.len() as u32,
                &mut required_size,
                0,
            )
        };
        if ok == 0 || required_size != 1 {
            return None;
        }
        battery_percent_from_property(property_type, &value)
    }

    fn friendly_name(device_info_set: *mut c_void, device: &mut DeviceInfoData) -> Option<String> {
        read_registry_text(device_info_set, device, SPDRP_FRIENDLYNAME)
            .or_else(|| read_registry_text(device_info_set, device, SPDRP_DEVICEDESC))
    }

    fn read_registry_text(
        device_info_set: *mut c_void,
        device: &mut DeviceInfoData,
        property: u32,
    ) -> Option<String> {
        let mut buffer = vec![0u16; 512];
        let mut data_type = 0;
        let mut required_size = 0;
        // SAFETY: the UTF-16 output buffer and size are valid for this property query.
        let ok = unsafe {
            SetupDiGetDeviceRegistryPropertyW(
                device_info_set,
                device,
                property,
                &mut data_type,
                buffer.as_mut_ptr().cast(),
                (buffer.len() * size_of::<u16>()) as u32,
                &mut required_size,
            )
        };
        if ok == 0 {
            return None;
        }
        let end = buffer
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(buffer.len());
        let value = String::from_utf16_lossy(&buffer[..end]).trim().to_owned();
        (!value.is_empty()).then_some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        battery_percent_from_property, classify, string_list_from_property, ReportedDevice,
    };
    use crate::devices::{DeviceKind, DeviceRule};

    fn reported(name: &str, categories: &[&str], container: u8) -> ReportedDevice {
        ReportedDevice {
            name: name.to_owned(),
            percent: 80,
            categories: categories.iter().map(|value| (*value).to_owned()).collect(),
            instance_id: "BTHLE\\DEV_000A454C6133".to_owned(),
            container: Some(vec![container]),
        }
    }

    #[test]
    fn devices_are_classified_hidden_deduplicated_and_sorted_by_kind() {
        let rules = vec![
            DeviceRule {
                prefix: "Node 75".to_owned(),
                kind: Some(DeviceKind::Keyboard),
            },
            DeviceRule {
                prefix: "Spare".to_owned(),
                kind: None,
            },
        ];
        let batteries = classify(
            vec![
                reported("MX Master 3S", &["Input.Mouse"], 1),
                reported("Node 75 HP JIS-1", &["Unknown"], 2),
                reported("Spare Mouse", &["Input.Mouse"], 3),
                reported("Node 75 HP JIS-1 (profile 2)", &["Unknown"], 2),
            ],
            &rules,
        );
        let summary: Vec<_> = batteries
            .iter()
            .map(|battery| (battery.name.as_str(), battery.kind))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("Node 75 HP JIS-1", DeviceKind::Keyboard),
                ("MX Master 3S", DeviceKind::Mouse),
            ]
        );
    }

    #[test]
    fn category_property_is_a_utf16_string_list() {
        let mut bytes = Vec::new();
        for unit in "Input.Mouse\0Unknown\0\0".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(
            string_list_from_property(0x2012, &bytes),
            vec!["Input.Mouse".to_owned(), "Unknown".to_owned()]
        );
        assert!(string_list_from_property(0x0012, &bytes).is_empty());
    }

    #[test]
    fn accepts_reported_bluetooth_battery_percentages() {
        assert_eq!(battery_percent_from_property(3, &[0]), Some(0));
        assert_eq!(battery_percent_from_property(3, &[100]), Some(100));
    }

    #[test]
    fn rejects_unknown_or_malformed_bluetooth_battery_values() {
        assert_eq!(battery_percent_from_property(3, &[101]), None);
        assert_eq!(battery_percent_from_property(3, &[255]), None);
        assert_eq!(battery_percent_from_property(4, &[75]), None);
        assert_eq!(battery_percent_from_property(3, &[]), None);
    }
}
