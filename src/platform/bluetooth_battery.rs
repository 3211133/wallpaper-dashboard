//! Reads battery percentages that Windows has received from connected Bluetooth devices.
//!
//! Some devices do not report battery data to Windows. Those devices simply do not appear in
//! this list; this module does not connect to or poll the Bluetooth radio directly.
//!
//! Whether a device is connected comes from its device container
//! (`DEVPKEY_DeviceContainer_IsConnected`), not from the node that holds the battery value:
//! a profile node such as Hands-Free AG keeps its last value and is not marked disconnected
//! when the headset goes away.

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

/// Writes a container id (a GUID as Windows stores it in memory) the way the container
/// query names it: `{de4342c5-306a-5244-bfb2-b83b73ae15eb}`.
fn container_text(bytes: &[u8]) -> Option<String> {
    let bytes: &[u8; 16] = bytes.try_into().ok()?;
    let data1 = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let data2 = u16::from_le_bytes([bytes[4], bytes[5]]);
    let data3 = u16::from_le_bytes([bytes[6], bytes[7]]);
    let tail: String = bytes[10..]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Some(format!(
        "{{{data1:08x}-{data2:04x}-{data3:04x}-{:02x}{:02x}-{tail}}}",
        bytes[8], bytes[9]
    ))
}

/// Keeps devices whose container is connected, applies the rules, drops hidden devices and
/// keeps one entry per device container (a headset can appear once per Bluetooth profile).
/// `connected` holds container ids in lower case.
fn classify(
    devices: Vec<ReportedDevice>,
    connected: &[String],
    rules: &[DeviceRule],
) -> Vec<BluetoothBattery> {
    let mut seen_containers = Vec::new();
    let mut batteries = Vec::new();
    for device in devices {
        let is_connected = device
            .container
            .as_deref()
            .and_then(container_text)
            .is_some_and(|container| connected.contains(&container));
        if !is_connected {
            continue;
        }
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
        // Without the connected list no device can be shown as connected.
        let Some(connected) = windows::connected_containers() else {
            return Vec::new();
        };
        if connected.is_empty() {
            return Vec::new();
        }
        classify(windows::read_battery_devices(), &connected, rules)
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
    const DEV_OBJECT_TYPE_DEVICE_CONTAINER: u32 = 2;
    const DEV_QUERY_FLAG_NONE: u32 = 0;
    const DEVPROP_STORE_SYSTEM: u32 = 0;
    const DEVPROP_OPERATOR_EQUALS: u32 = 2;
    const DEVPROP_TYPE_BOOLEAN: u32 = 0x0011;
    const DEVPROP_TRUE: u8 = 0xff;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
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

    // DEVPKEY_DeviceContainer_IsConnected: whether the physical device is connected now.
    const CONTAINER_IS_CONNECTED: DevPropKey = DevPropKey {
        format_id: CONTAINER_CATEGORY.format_id,
        property_id: 55,
    };

    #[repr(C)]
    struct DevPropCompKey {
        key: DevPropKey,
        store: u32,
        locale_name: *const u16,
    }

    #[repr(C)]
    struct DevProperty {
        comp_key: DevPropCompKey,
        property_type: u32,
        buffer_size: u32,
        buffer: *mut c_void,
    }

    #[repr(C)]
    struct DevPropFilterExpression {
        operator: u32,
        property: DevProperty,
    }

    #[repr(C)]
    struct DevObject {
        object_type: u32,
        object_id: *const u16,
        property_count: u32,
        properties: *const DevProperty,
    }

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

    // cfgmgr32.dll exports these (Windows 10 and later), but the SDK's cfgmgr32.lib does not
    // list them, so the import is generated here.
    #[link(name = "cfgmgr32", kind = "raw-dylib")]
    unsafe extern "system" {
        fn DevGetObjects(
            object_type: u32,
            query_flags: u32,
            requested_count: u32,
            requested: *const DevPropCompKey,
            filter_count: u32,
            filter: *const DevPropFilterExpression,
            object_count: *mut u32,
            objects: *mut *const DevObject,
        ) -> i32;
        fn DevFreeObjects(object_count: u32, objects: *const DevObject);
    }

    /// The ids (lower case) of the device containers Windows reports as connected, or None
    /// when the query fails. Containers are read from Windows' store and answer in a few
    /// milliseconds; association endpoints would say the same but wait for a Bluetooth scan.
    pub(super) fn connected_containers() -> Option<Vec<String>> {
        let mut is_true = DEVPROP_TRUE;
        let filter = [DevPropFilterExpression {
            operator: DEVPROP_OPERATOR_EQUALS,
            property: DevProperty {
                comp_key: DevPropCompKey {
                    key: CONTAINER_IS_CONNECTED,
                    store: DEVPROP_STORE_SYSTEM,
                    locale_name: ptr::null(),
                },
                property_type: DEVPROP_TYPE_BOOLEAN,
                buffer_size: 1,
                buffer: (&mut is_true as *mut u8).cast(),
            },
        }];
        let mut count = 0;
        let mut objects: *const DevObject = ptr::null();
        // SAFETY: the filter (and the byte it points to) outlives the call and its count matches;
        // the results are released with DevFreeObjects below.
        let result = unsafe {
            DevGetObjects(
                DEV_OBJECT_TYPE_DEVICE_CONTAINER,
                DEV_QUERY_FLAG_NONE,
                0,
                ptr::null(),
                filter.len() as u32,
                filter.as_ptr(),
                &mut count,
                &mut objects,
            )
        };
        if result < 0 {
            return None;
        }
        let mut containers = Vec::new();
        if !objects.is_null() {
            // SAFETY: DevGetObjects returned `count` objects at `objects`.
            let list = unsafe { std::slice::from_raw_parts(objects, count as usize) };
            for object in list {
                if object.object_id.is_null() {
                    continue;
                }
                // SAFETY: the object id is a null-terminated UTF-16 string owned by the result.
                let id = unsafe {
                    let mut length = 0;
                    while *object.object_id.add(length) != 0 {
                        length += 1;
                    }
                    String::from_utf16_lossy(std::slice::from_raw_parts(object.object_id, length))
                };
                containers.push(id.to_ascii_lowercase());
            }
            // SAFETY: these are the objects DevGetObjects returned, freed once.
            unsafe { DevFreeObjects(count, objects) };
        }
        Some(containers)
    }

    struct DeviceInfoSet(*mut c_void);

    impl Drop for DeviceInfoSet {
        fn drop(&mut self) {
            // SAFETY: this handle is returned by SetupDiGetClassDevsW and owned by this wrapper.
            unsafe { SetupDiDestroyDeviceInfoList(self.0) };
        }
    }

    pub(super) fn read_battery_devices() -> Vec<ReportedDevice> {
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
        battery_percent_from_property, classify, container_text, string_list_from_property,
        ReportedDevice,
    };
    use crate::devices::{DeviceKind, DeviceRule};

    fn reported(name: &str, categories: &[&str], container: u8) -> ReportedDevice {
        ReportedDevice {
            name: name.to_owned(),
            percent: 80,
            categories: categories.iter().map(|value| (*value).to_owned()).collect(),
            instance_id: "BTHLE\\DEV_000A454C6133".to_owned(),
            container: Some(container_bytes(container)),
        }
    }

    /// A container id whose last byte is `last`; its text is `container_id(last)`.
    fn container_bytes(last: u8) -> Vec<u8> {
        let mut bytes = vec![0u8; 16];
        bytes[15] = last;
        bytes
    }

    fn container_id(last: u8) -> String {
        format!("{{00000000-0000-0000-0000-0000000000{last:02x}}}")
    }

    #[test]
    fn devices_whose_container_is_not_connected_are_left_out() {
        let headset = reported("LE_ATH-M50xBT2 Hands-Free AG", &["Audio.Headphone"], 1);
        let keyboard = reported("Node 75 HP JIS-1", &["Input.Keyboard"], 2);
        let mut unknown = reported("No container", &["Input.Mouse"], 3);
        unknown.container = None;
        let batteries = classify(vec![headset, keyboard, unknown], &[container_id(2)], &[]);
        let names: Vec<_> = batteries
            .iter()
            .map(|battery| battery.name.as_str())
            .collect();
        assert_eq!(names, vec!["Node 75 HP JIS-1"]);
    }

    #[test]
    fn container_ids_are_written_like_the_container_query_names_them() {
        // {65817550-5571-5244-b14c-ab82d7e1cdab} as Windows stores it in memory.
        let bytes = [
            0x50, 0x75, 0x81, 0x65, 0x71, 0x55, 0x44, 0x52, 0xb1, 0x4c, 0xab, 0x82, 0xd7, 0xe1,
            0xcd, 0xab,
        ];
        assert_eq!(
            container_text(&bytes).as_deref(),
            Some("{65817550-5571-5244-b14c-ab82d7e1cdab}")
        );
        assert_eq!(container_text(&bytes[..15]), None);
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
            &[container_id(1), container_id(2), container_id(3)],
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
