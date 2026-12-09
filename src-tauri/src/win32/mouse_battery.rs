//! Battery of a wireless mouse, from whichever source answers first:
//! 1. Razer (`razer.rs`, its own protocol);
//! 2. Logitech HID++ 2.0 (Unifying / Bolt / Lightspeed receivers, cable, Bluetooth): features 0x1004 unified battery,
//!    0x1000 battery status, 0x1001 battery voltage (protocol as documented by Solaar);
//! 3. the standard HID « Battery Strength » usage (page 0x06, usage 0x20) on a mouse's own device;
//! 4. Bluetooth: the level Windows shows in Settings › Bluetooth (DEVPKEY_Bluetooth_Battery) on a mouse's device.
//! « A mouse's device » = a device in the same container (physical device) as a node of the Mouse class.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_ALLCLASSES, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, GUID_DEVCLASS_MOUSE, HDEVINFO, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
    SP_DEVINFO_DATA, SetupDiEnumDeviceInfo, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
    SetupDiGetDevicePropertyW,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HIDD_ATTRIBUTES, HIDP_CAPS, HIDP_REPORT_TYPE, HIDP_VALUE_CAPS, HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetFeature, HidD_GetHidGuid,
    HidD_GetInputReport, HidD_GetPreparsedData, HidD_GetProductString, HidP_Feature, HidP_GetCaps, HidP_GetUsageValue, HidP_GetValueCaps, HidP_Input,
    PHIDP_PREPARSED_DATA,
};
use windows::Win32::Devices::Properties::DEVPROPTYPE;
use windows::Win32::Foundation::{DEVPROPKEY, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadFile, WriteFile};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::{GUID, PCWSTR};

use super::from_wide;
use super::razer::{DevInfo, Handle, MouseBattery};

/// Battery of the first wireless mouse that answers, `None` when none does (receiver out, mouse asleep).
/// Blocking: up to a few seconds while Logitech receivers are probed.
pub fn read() -> Option<MouseBattery> {
    super::razer::read().or_else(|| {
        let mice = mouse_containers();
        let ifaces = hid_interfaces();
        logitech(&ifaces).or_else(|| hid_standard(&ifaces, &mice)).or_else(|| bluetooth(&mice))
    })
}

// ------------------------------------------------------------------------------------------- devices

const fn key(fmtid: u128, pid: u32) -> DEVPROPKEY {
    DEVPROPKEY { fmtid: GUID::from_u128(fmtid), pid }
}
const DEVPKEY_DEVICE_CONTAINER_ID: DEVPROPKEY = key(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c, 2);
const DEVPKEY_DEVICE_FRIENDLY_NAME: DEVPROPKEY = key(0xa45c254e_df1c_4efd_8020_67d146a850e0, 14);
const DEVPKEY_NAME: DEVPROPKEY = key(0xb725f130_47ef_101a_a5f1_02608c9eebac, 10);
/// The level Windows shows for a Bluetooth device in Settings (a byte, 0..100).
const DEVPKEY_BLUETOOTH_BATTERY: DEVPROPKEY = key(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5, 2);
/// Container of built-in devices that share no physical device (a laptop's touchpad).
const NULL_CONTAINER: GUID = GUID::from_u128(0x00000000_0000_0000_ffff_ffffffffffff);

fn prop(set: HDEVINFO, data: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<Vec<u8>> {
    let mut kind = DEVPROPTYPE::default();
    let mut buf = vec![0u8; 512];
    let mut need = 0u32;
    unsafe { SetupDiGetDevicePropertyW(set, data, key, &mut kind, Some(&mut buf), Some(&mut need), 0) }.ok()?;
    buf.truncate(need as usize);
    Some(buf)
}

fn prop_guid(set: HDEVINFO, data: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<GUID> {
    let b = prop(set, data, key)?;
    (b.len() == 16).then(|| unsafe { std::ptr::read_unaligned(b.as_ptr() as *const GUID) })
}

fn prop_string(set: HDEVINFO, data: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<String> {
    let b = prop(set, data, key)?;
    let wide: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Some(from_wide(&wide).trim().to_string()).filter(|s| !s.is_empty())
}

/// Calls `f` for every device of `set`.
fn each_device(set: HDEVINFO, mut f: impl FnMut(&SP_DEVINFO_DATA)) {
    for index in 0..4096u32 {
        let mut data = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
        if unsafe { SetupDiEnumDeviceInfo(set, index, &mut data) }.is_err() {
            break;
        }
        f(&data);
    }
}

/// Containers (physical devices) that hold a present Mouse-class node.
fn mouse_containers() -> HashSet<GUID> {
    let mut out = HashSet::new();
    let Ok(set) = (unsafe { SetupDiGetClassDevsW(Some(&GUID_DEVCLASS_MOUSE), PCWSTR::null(), None, DIGCF_PRESENT) }) else { return out };
    let set = DevInfo(set);
    each_device(set.0, |d| {
        if let Some(c) = prop_guid(set.0, d, &DEVPKEY_DEVICE_CONTAINER_ID).filter(|c| *c != NULL_CONTAINER) {
            out.insert(c);
        }
    });
    out
}

fn bluetooth(mice: &HashSet<GUID>) -> Option<MouseBattery> {
    if mice.is_empty() {
        return None;
    }
    let set = DevInfo(unsafe { SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_ALLCLASSES | DIGCF_PRESENT) }.ok()?);
    let mut found = None;
    each_device(set.0, |d| {
        if found.is_some() || !prop_guid(set.0, d, &DEVPKEY_DEVICE_CONTAINER_ID).is_some_and(|c| mice.contains(&c)) {
            return;
        }
        let Some(&[level]) = prop(set.0, d, &DEVPKEY_BLUETOOTH_BATTERY).as_deref() else { return };
        let name = prop_string(set.0, d, &DEVPKEY_DEVICE_FRIENDLY_NAME).or_else(|| prop_string(set.0, d, &DEVPKEY_NAME)).unwrap_or_else(|| "Bluetooth".into());
        found = Some(MouseBattery { name, percent: level.min(100), charging: false });
    });
    found
}

// ------------------------------------------------------------------------------------------- HID

pub struct HidIface {
    pub path: Vec<u16>,
    pub container: Option<GUID>,
}

/// Every present HID collection: its device path (NUL-terminated) and container.
pub fn hid_interfaces() -> Vec<HidIface> {
    let mut out = Vec::new();
    unsafe {
        let guid = HidD_GetHidGuid();
        let Ok(set) = SetupDiGetClassDevsW(Some(&guid), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) else { return out };
        let set = DevInfo(set);
        for index in 0..512u32 {
            let mut iface = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInterfaces(set.0, None, &guid, index, &mut iface).is_err() {
                break;
            }
            let mut required = 0u32;
            let _ = SetupDiGetDeviceInterfaceDetailW(set.0, &iface, None, 0, Some(&mut required), None);
            if required == 0 {
                continue;
            }
            let mut storage = vec![0u32; (required as usize).div_ceil(4)];
            let detail = storage.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            let mut data = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiGetDeviceInterfaceDetailW(set.0, &iface, Some(detail), required, None, Some(&mut data)).is_err() {
                continue;
            }
            let start = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let len = (0..).take_while(|&i| *start.add(i) != 0).count();
            let mut path = std::slice::from_raw_parts(start, len).to_vec();
            path.push(0);
            out.push(HidIface { path, container: prop_guid(set.0, &data, &DEVPKEY_DEVICE_CONTAINER_ID) });
        }
    }
    out
}

/// Opens a HID collection: access 0 (feature / input reports only: Windows refuses read access to mouse
/// collections), or read + write overlapped for a vendor collection talked to with ReadFile / WriteFile.
pub fn open_hid(path: &[u16], read_write: bool) -> Option<Handle> {
    let (access, flags) = if read_write { (GENERIC_READ.0 | GENERIC_WRITE.0, FILE_FLAG_OVERLAPPED) } else { (0, Default::default()) };
    unsafe { CreateFileW(PCWSTR(path.as_ptr()), access, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, flags, None) }.ok().map(Handle)
}

fn attributes(dev: &Handle) -> Option<HIDD_ATTRIBUTES> {
    let mut attrs = HIDD_ATTRIBUTES { Size: size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
    unsafe { HidD_GetAttributes(dev.0, &mut attrs) }.then_some(attrs)
}

struct Preparsed(PHIDP_PREPARSED_DATA);
impl Drop for Preparsed {
    fn drop(&mut self) {
        unsafe {
            let _ = HidD_FreePreparsedData(self.0);
        }
    }
}

fn preparsed(dev: &Handle) -> Option<(Preparsed, HIDP_CAPS)> {
    let mut pre = PHIDP_PREPARSED_DATA::default();
    if !unsafe { HidD_GetPreparsedData(dev.0, &mut pre) } {
        return None;
    }
    let pre = Preparsed(pre);
    let mut caps = HIDP_CAPS::default();
    unsafe { HidP_GetCaps(pre.0, &mut caps) }.is_ok().then_some((pre, caps))
}

pub fn hid_product(dev: &Handle) -> Option<String> {
    let mut buf = [0u16; 128];
    let ok = unsafe { HidD_GetProductString(dev.0, buf.as_mut_ptr() as *mut _, (buf.len() * 2) as u32) };
    Some(from_wide(&buf).trim().to_string()).filter(|s| ok && !s.is_empty())
}

const BATTERY_PAGE: u16 = 0x06;
const BATTERY_STRENGTH: u16 = 0x20;

/// Raw `value` in `min..=max` -> percent.
fn scaled(value: i64, min: i64, max: i64) -> Option<u8> {
    (max > min).then(|| ((value.clamp(min, max) - min) * 100 / (max - min)) as u8)
}

/// The Battery Strength value of one collection, from a feature or an input report.
fn battery_strength(dev: &Handle) -> Option<u8> {
    let (pre, caps) = preparsed(dev)?;
    for (kind, count, len) in [(HidP_Feature, caps.NumberFeatureValueCaps, caps.FeatureReportByteLength), (HidP_Input, caps.NumberInputValueCaps, caps.InputReportByteLength)] {
        if count == 0 || len == 0 {
            continue;
        }
        let mut values = vec![HIDP_VALUE_CAPS::default(); usize::from(count)];
        let mut n = count;
        if unsafe { HidP_GetValueCaps(kind, values.as_mut_ptr(), &mut n, pre.0) }.is_err() {
            continue;
        }
        for v in values.iter().take(usize::from(n)) {
            let usage = unsafe { if v.IsRange { (v.Anonymous.Range.UsageMin..=v.Anonymous.Range.UsageMax).contains(&BATTERY_STRENGTH) } else { v.Anonymous.NotRange.Usage == BATTERY_STRENGTH } };
            if v.UsagePage != BATTERY_PAGE || !usage {
                continue;
            }
            if let Some(p) = read_value(dev, &pre, kind, len, v) {
                return Some(p);
            }
        }
    }
    None
}

fn read_value(dev: &Handle, pre: &Preparsed, kind: HIDP_REPORT_TYPE, len: u16, v: &HIDP_VALUE_CAPS) -> Option<u8> {
    let mut report = vec![0u8; usize::from(len)];
    report[0] = v.ReportID;
    let ok = unsafe {
        if kind == HidP_Feature {
            HidD_GetFeature(dev.0, report.as_mut_ptr() as *mut _, u32::from(len))
        } else {
            HidD_GetInputReport(dev.0, report.as_mut_ptr() as *mut _, u32::from(len))
        }
    };
    if !ok {
        return None;
    }
    let mut value = 0u32;
    unsafe { HidP_GetUsageValue(kind, BATTERY_PAGE, Some(v.LinkCollection), BATTERY_STRENGTH, &mut value, pre.0, &report) }.ok().ok()?;
    scaled(i64::from(value), i64::from(v.LogicalMin), i64::from(v.LogicalMax))
}

fn hid_standard(ifaces: &[HidIface], mice: &HashSet<GUID>) -> Option<MouseBattery> {
    ifaces.iter().filter(|i| i.container.is_some_and(|c| mice.contains(&c))).find_map(|i| {
        let dev = open_hid(&i.path, false)?;
        let percent = battery_strength(&dev)?;
        Some(MouseBattery { name: hid_product(&dev).unwrap_or_else(|| "Mouse".into()), percent, charging: false })
    })
}

// ------------------------------------------------------------------------------------------- Logitech HID++

const LOGITECH_VID: u16 = 0x046D;
/// HID++ long reports: 20 bytes, report id 0x11, on the vendor collection FF00:0002.
const LONG: u8 = 0x11;
const LONG_LEN: usize = 20;
/// Our software id, echoed in every answer (low nibble of the function byte).
const SW_ID: u8 = 0x0A;
/// Receiver slots 1..6, then 0xFF for a mouse on a cable or Bluetooth.
const DEVICE_INDEXES: [u8; 7] = [1, 2, 3, 4, 5, 6, 0xFF];
const ANSWER_WITHIN: Duration = Duration::from_millis(250);

const DEVICE_NAME: u16 = 0x0005;
const BATTERY_STATUS: u16 = 0x1000;
const BATTERY_VOLTAGE: u16 = 0x1001;
const UNIFIED_BATTERY: u16 = 0x1004;
/// getDeviceType answers that are pointing devices: mouse, trackpad, trackball.
const POINTING: [u8; 3] = [3, 4, 5];

/// The collection, slot and battery feature (id, index) that answered last time.
static FOUND: Mutex<Option<(Vec<u16>, u8, u16, u8)>> = Mutex::new(None);

fn request(device: u8, feature_index: u8, function: u8, params: &[u8]) -> [u8; LONG_LEN] {
    let mut r = [0u8; LONG_LEN];
    r[0] = LONG;
    r[1] = device;
    r[2] = feature_index;
    r[3] = (function << 4) | SW_ID;
    r[4..4 + params.len()].copy_from_slice(params);
    r
}

enum Reply<'a> {
    Answer(&'a [u8]),
    Error,
    Other,
}

/// Matches an incoming report to `req`: its answer's parameters, a HID++ 2.0 error, or something else (a notification).
fn reply<'a>(req: &[u8; LONG_LEN], r: &'a [u8]) -> Reply<'a> {
    if r.len() < 7 || r[1] != req[1] {
        return Reply::Other;
    }
    if r[2] == 0xFF && r[3] == req[2] && r[4] == req[3] {
        return Reply::Error;
    }
    // HID++ 1.0 error (slot empty, mouse off): 0x8F, then the request's index and function.
    if r[2] == 0x8F && r[3] == req[2] && r[4] == req[3] {
        return Reply::Error;
    }
    if (r[0] == LONG || r[0] == 0x10) && r[2] == req[2] && r[3] == req[3] { Reply::Answer(&r[4..]) } else { Reply::Other }
}

struct Event(HANDLE);
impl Drop for Event {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

/// Sends `req` and waits for its answer (parameters, 16 bytes).
fn exchange(dev: &Handle, req: [u8; LONG_LEN]) -> Option<[u8; 16]> {
    let event = Event(unsafe { CreateEventW(None, true, false, PCWSTR::null()) }.ok()?);
    let mut ov = OVERLAPPED { hEvent: event.0, ..Default::default() };
    unsafe {
        if let Err(e) = WriteFile(dev.0, Some(&req), None, Some(&mut ov)) {
            if e.code() != ERROR_IO_PENDING.to_hresult() {
                return None;
            }
        }
        let mut written = 0u32;
        GetOverlappedResult(dev.0, &ov, &mut written, true).ok()?;
    }
    let deadline = Instant::now() + ANSWER_WITHIN;
    let mut buf = [0u8; 64];
    loop {
        let left = deadline.checked_duration_since(Instant::now())?;
        let mut ov = OVERLAPPED { hEvent: event.0, ..Default::default() };
        let mut read = 0u32;
        unsafe {
            if let Err(e) = ReadFile(dev.0, Some(&mut buf), None, Some(&mut ov)) {
                if e.code() != ERROR_IO_PENDING.to_hresult() {
                    return None;
                }
            }
            if WaitForSingleObject(event.0, left.as_millis() as u32) != WAIT_OBJECT_0 {
                // Cancelled and waited for: the buffer must not be written after we return.
                let _ = CancelIoEx(dev.0, Some(&ov));
                let _ = GetOverlappedResult(dev.0, &ov, &mut read, true);
                return None;
            }
            GetOverlappedResult(dev.0, &ov, &mut read, false).ok()?;
        }
        match reply(&req, &buf[..read as usize]) {
            Reply::Answer(p) => {
                let mut out = [0u8; 16];
                let n = p.len().min(16);
                out[..n].copy_from_slice(&p[..n]);
                return Some(out);
            }
            Reply::Error => return None,
            Reply::Other => {}
        }
    }
}

/// Index of `feature` on `device`, `None` when unsupported or the device does not answer.
fn feature_index(dev: &Handle, device: u8, feature: u16) -> Option<u8> {
    let [hi, lo] = feature.to_be_bytes();
    let answer = exchange(dev, request(device, 0, 0, &[hi, lo]))?;
    (answer[0] != 0).then_some(answer[0])
}

/// Percent and charging from one battery feature's answer.
fn battery_from(feature: u16, p: &[u8; 16]) -> Option<(u8, bool)> {
    match feature {
        // get_status: state of charge, level flags, charging status (1 charging, 2 slow charging, 3 full).
        UNIFIED_BATTERY => Some((p[0].min(100), matches!(p[2], 1 | 2))),
        // discharge level, next level, status (1 recharging, 2 almost full, 3 full, 4 slow recharge).
        BATTERY_STATUS => Some((p[0].min(100), matches!(p[2], 1 | 2 | 4))),
        // millivolts (big endian), flags (bit 7: charging).
        BATTERY_VOLTAGE => Some((voltage_percent(u16::from_be_bytes([p[0], p[1]])), p[2] & 0x80 != 0)),
        _ => None,
    }
}

/// Li-ion curve Solaar uses for 0x1001 mice (mV -> %), linear between points.
fn voltage_percent(mv: u16) -> u8 {
    const CURVE: [(u16, u8); 13] = [(4186, 100), (4067, 90), (3989, 80), (3922, 70), (3859, 60), (3811, 50), (3778, 40), (3751, 30), (3717, 20), (3671, 10), (3646, 5), (3579, 2), (3500, 0)];
    if mv >= CURVE[0].0 {
        return 100;
    }
    for w in CURVE.windows(2) {
        let ((hi_mv, hi_p), (lo_mv, lo_p)) = (w[0], w[1]);
        if mv >= lo_mv {
            let span = u32::from(hi_mv - lo_mv);
            return lo_p + ((u32::from(mv - lo_mv) * u32::from(hi_p - lo_p) + span / 2) / span) as u8;
        }
    }
    0
}

fn logitech_name(dev: &Handle, device: u8) -> Option<(String, Option<u8>)> {
    let index = feature_index(dev, device, DEVICE_NAME)?;
    let kind = exchange(dev, request(device, index, 2, &[])).map(|a| a[0]);
    let len = usize::from(exchange(dev, request(device, index, 0, &[]))?[0]);
    let mut name = Vec::new();
    while name.len() < len {
        let chunk = exchange(dev, request(device, index, 1, &[name.len() as u8]))?;
        let take = (len - name.len()).min(16);
        if chunk[..take].iter().all(|&b| b == 0) {
            break;
        }
        name.extend_from_slice(&chunk[..take]);
    }
    Some((String::from_utf8_lossy(&name).trim_end_matches('\0').trim().to_string(), kind))
}

fn logitech_read(dev: &Handle, device: u8, feature: u16, index: u8) -> Option<MouseBattery> {
    let function = if feature == UNIFIED_BATTERY { 1 } else { 0 };
    let (percent, charging) = battery_from(feature, &exchange(dev, request(device, index, function, &[]))?)?;
    let name = logitech_name(dev, device).map(|(n, _)| n).filter(|n| !n.is_empty()).unwrap_or_else(|| "Logitech".into());
    Some(MouseBattery { name, percent, charging })
}

fn logitech(ifaces: &[HidIface]) -> Option<MouseBattery> {
    let known = FOUND.lock().clone();
    if let Some((path, device, feature, index)) = known {
        if let Some(b) = open_hid(&path, true).and_then(|dev| logitech_read(&dev, device, feature, index)) {
            return Some(b);
        }
        *FOUND.lock() = None;
    }
    for iface in ifaces {
        let Some(dev) = open_hid(&iface.path, true) else { continue };
        let long_collection = attributes(&dev).is_some_and(|a| a.VendorID == LOGITECH_VID)
            && preparsed(&dev).is_some_and(|(_, caps)| caps.UsagePage == 0xFF00 && caps.Usage == 0x0002);
        if !long_collection {
            continue;
        }
        for device in DEVICE_INDEXES {
            // Root ping (getProtocolVersion): only a HID++ 2.0 device in that slot answers it.
            if exchange(&dev, request(device, 0, 1, &[0, 0, 0x5A])).is_none() {
                continue;
            }
            if logitech_name(&dev, device).and_then(|(_, kind)| kind).is_some_and(|k| !POINTING.contains(&k)) {
                continue; // a keyboard on the same receiver
            }
            for feature in [UNIFIED_BATTERY, BATTERY_STATUS, BATTERY_VOLTAGE] {
                let Some(index) = feature_index(&dev, device, feature) else { continue };
                if let Some(b) = logitech_read(&dev, device, feature, index) {
                    *FOUND.lock() = Some((iface.path.clone(), device, feature, index));
                    return Some(b);
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidpp_requests_and_replies() {
        let req = request(1, 0, 0, &[0x10, 0x04]);
        assert_eq!(&req[..6], &[0x11, 0x01, 0x00, 0x0A, 0x10, 0x04]);
        let mut ok = [0u8; 20];
        ok[..5].copy_from_slice(&[0x11, 0x01, 0x00, 0x0A, 0x07]);
        assert!(matches!(reply(&req, &ok), Reply::Answer(p) if p[0] == 7));
        assert!(matches!(reply(&req, &[0x11, 0x01, 0xFF, 0x00, 0x0A, 0x05, 0, 0]), Reply::Error));
        assert!(matches!(reply(&req, &[0x10, 0x01, 0x8F, 0x00, 0x0A, 0x09, 0]), Reply::Error));
        assert!(matches!(reply(&req, &[0x11, 0x02, 0x00, 0x0A, 0, 0, 0]), Reply::Other), "another slot");
        assert!(matches!(reply(&req, &[0x11, 0x01, 0x04, 0x00, 0, 0, 0]), Reply::Other), "a notification");
    }

    #[test]
    fn battery_answers() {
        let mut p = [0u8; 16];
        p[0] = 76;
        p[2] = 1;
        assert_eq!(battery_from(UNIFIED_BATTERY, &p), Some((76, true)));
        p[2] = 3;
        assert_eq!(battery_from(UNIFIED_BATTERY, &p), Some((76, false)));
        assert_eq!(battery_from(BATTERY_STATUS, &p), Some((76, false)));
        p[..3].copy_from_slice(&[0x0F, 0x1A, 0x80]); // 3866 mV, charging
        assert_eq!(battery_from(BATTERY_VOLTAGE, &p), Some((61, true)));
    }

    #[test]
    fn voltage_curve() {
        assert_eq!(voltage_percent(4200), 100);
        assert_eq!(voltage_percent(4186), 100);
        assert_eq!(voltage_percent(3811), 50);
        assert_eq!(voltage_percent(3400), 0);
        assert!((60..=70).contains(&voltage_percent(3890)));
    }

    #[test]
    fn battery_strength_scales_to_its_range() {
        assert_eq!(scaled(50, 0, 100), Some(50));
        assert_eq!(scaled(255, 0, 255), Some(100));
        assert_eq!(scaled(300, 0, 255), Some(100));
        assert_eq!(scaled(5, 0, 0), None);
    }
}
