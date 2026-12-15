//! Reads battery percentages that Windows has received from connected Bluetooth devices.
//!
//! Some devices do not report battery data to Windows. Those devices simply do not appear in
//! this list; this module does not connect to or poll the Bluetooth radio directly.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothBattery {
    pub name: String,
    pub percent: u8,
}

const DEVPROP_TYPE_BYTE: u32 = 0x0003;

fn battery_percent_from_property(property_type: u32, value: &[u8]) -> Option<u8> {
    if property_type != DEVPROP_TYPE_BYTE || value.len() != 1 || value[0] > 100 {
        return None;
    }
    Some(value[0])
}

pub fn read_connected_batteries() -> Vec<BluetoothBattery> {
    #[cfg(windows)]
    {
        windows::read_connected_batteries()
    }

    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(windows)]
mod windows {
    use super::{battery_percent_from_property, BluetoothBattery};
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

    pub(super) fn read_connected_batteries() -> Vec<BluetoothBattery> {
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
        let mut batteries = Vec::new();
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
            batteries.push(BluetoothBattery { name, percent });
        }

        batteries.sort_by(|left, right| {
            left.name
                .to_lowercase()
                .cmp(&right.name.to_lowercase())
                .then_with(|| left.percent.cmp(&right.percent))
        });
        batteries.dedup_by(|left, right| {
            left.name.eq_ignore_ascii_case(&right.name) && left.percent == right.percent
        });
        batteries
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
    use super::battery_percent_from_property;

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
