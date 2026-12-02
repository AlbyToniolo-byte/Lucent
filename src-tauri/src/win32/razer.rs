//! « Souris Razer »: battery of a wireless Razer mouse, read straight from its HID interface
//! (no Razer Synapse). Port of the MouseBattery tool; protocol reverse-engineered by OpenRazer.
//!
//! Every command is a 90-byte feature report (sent with report id 0, so 91 bytes on the wire):
//! `[0] status [1] transaction id [2..4] remaining packets [4] protocol [5] data size
//!  [6] command class [7] command id [8..88] arguments [88] CRC (XOR of bytes 2..87) [89] reserved`.
//! Battery = class 0x07 / command 0x80 (0..255), charging = class 0x07 / command 0x84.
//!
//! Every Razer interface (VID 0x1532, usage page 0x01) is tried with the transaction ids recent
//! models use until one answers; the working (path, id) is kept for the next reads.
//! Tested by its author on the DeathAdder V3 Pro (dongle PID 0x00B3, cable PID 0x00B6).

use std::time::Duration;

use parking_lot::Mutex;
use serde::Serialize;
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, HDEVINFO, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    HIDD_ATTRIBUTES, HIDP_CAPS, HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetFeature, HidD_GetHidGuid, HidD_GetPreparsedData,
    HidD_GetProductString, HidD_SetFeature, HidP_GetCaps, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows::core::PCWSTR;

use super::from_wide;

const RAZER_VID: u16 = 0x1532;
/// Recent models answer on 0x1F; older ones on 0xFF or 0x3F.
const TRANSACTION_IDS: [u8; 3] = [0x1F, 0xFF, 0x3F];
const REPORT_LEN: usize = 90;
const BATTERY: (u8, u8) = (0x07, 0x80);
const CHARGING: (u8, u8) = (0x07, 0x84);

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MouseBattery {
    pub name: String,
    pub percent: u8,
    pub charging: bool,
}

/// The 90-byte request for `class`/`command` with `size` argument bytes.
fn request(tid: u8, (class, command): (u8, u8), size: u8) -> [u8; REPORT_LEN] {
    let mut r = [0u8; REPORT_LEN];
    r[1] = tid;
    r[5] = size;
    r[6] = class;
    r[7] = command;
    r[88] = r[2..88].iter().fold(0, |crc, b| crc ^ b);
    r
}

/// The arguments of a successful answer (status 0x02, same class and command), else `None`.
fn answer(resp: &[u8], (class, command): (u8, u8)) -> Option<&[u8]> {
    (resp.len() >= 88 && resp[0] == 0x02 && resp[6] == class && resp[7] == command).then(|| &resp[8..88])
}

/// Raw battery byte (0..255) -> percent, rounded like the original tool.
fn percent(raw: u8) -> u8 {
    (f32::from(raw) / 255.0 * 100.0).round() as u8
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

struct DevInfo(HDEVINFO);
impl Drop for DevInfo {
    fn drop(&mut self) {
        unsafe {
            let _ = SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}

/// Access 0 is enough for feature reports, and Windows refuses read access to mouse collections.
fn open(path: &[u16]) -> Option<Handle> {
    unsafe { CreateFileW(PCWSTR(path.as_ptr()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }
        .ok()
        .map(Handle)
}

/// Sends one command and returns the 90 answer bytes (report id stripped).
fn query(dev: &Handle, tid: u8, cmd: (u8, u8)) -> Option<[u8; REPORT_LEN]> {
    let mut out = [0u8; REPORT_LEN + 1];
    out[1..].copy_from_slice(&request(tid, cmd, 0x02));
    unsafe {
        if !HidD_SetFeature(dev.0, out.as_ptr() as *const _, out.len() as u32) {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50)); // the device needs a moment to answer
        let mut back = [0u8; REPORT_LEN + 1];
        if !HidD_GetFeature(dev.0, back.as_mut_ptr() as *mut _, back.len() as u32) {
            return None;
        }
        let mut resp = [0u8; REPORT_LEN];
        resp.copy_from_slice(&back[1..]);
        Some(resp)
    }
}

/// Device paths of the Razer HID collections on usage page 0x01 with 91-byte feature reports.
fn razer_paths() -> Vec<Vec<u16>> {
    let mut paths = Vec::new();
    unsafe {
        let guid = HidD_GetHidGuid();
        let Ok(set) = SetupDiGetClassDevsW(Some(&guid), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) else { return paths };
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
            if SetupDiGetDeviceInterfaceDetailW(set.0, &iface, Some(detail), required, None, None).is_err() {
                continue;
            }
            let start = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let len = (0..).take_while(|&i| *start.add(i) != 0).count();
            let mut path = std::slice::from_raw_parts(start, len).to_vec();
            path.push(0);
            let Some(dev) = open(&path) else { continue };
            let mut attrs = HIDD_ATTRIBUTES { Size: size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
            if !HidD_GetAttributes(dev.0, &mut attrs) || attrs.VendorID != RAZER_VID {
                continue;
            }
            let mut pre = PHIDP_PREPARSED_DATA::default();
            if !HidD_GetPreparsedData(dev.0, &mut pre) {
                continue;
            }
            let mut caps = HIDP_CAPS::default();
            let ok = HidP_GetCaps(pre, &mut caps).is_ok();
            let _ = HidD_FreePreparsedData(pre);
            if ok && caps.UsagePage == 0x01 && usize::from(caps.FeatureReportByteLength) >= REPORT_LEN + 1 {
                paths.push(path);
            }
        }
    }
    paths
}

fn product_name(dev: &Handle) -> String {
    let mut buf = [0u16; 128];
    let ok = unsafe { HidD_GetProductString(dev.0, buf.as_mut_ptr() as *mut _, (buf.len() * 2) as u32) };
    let name = if ok { from_wide(&buf) } else { String::new() };
    if name.trim().is_empty() { "Razer".into() } else { name.trim().to_string() }
}

/// The interface and transaction id that answered last time.
static FOUND: Mutex<Option<(Vec<u16>, u8)>> = Mutex::new(None);

fn read_from(path: &[u16], tid: u8) -> Option<MouseBattery> {
    let dev = open(path)?;
    let battery = query(&dev, tid, BATTERY)?;
    let raw = answer(&battery, BATTERY)?[1];
    let charging = query(&dev, tid, CHARGING).as_ref().and_then(|r| answer(r, CHARGING)).is_some_and(|a| a[1] != 0);
    Some(MouseBattery { name: product_name(&dev), percent: percent(raw), charging })
}

/// Battery of the first Razer mouse that answers, `None` when none does (dongle out, mouse asleep).
/// Blocking: up to ~1 s while every interface is probed.
pub fn read() -> Option<MouseBattery> {
    let known = FOUND.lock().clone();
    if let Some((path, tid)) = known {
        if let Some(b) = read_from(&path, tid) {
            return Some(b);
        }
        *FOUND.lock() = None; // dongle replugged or mouse switched: probe again
    }
    for path in razer_paths() {
        for tid in TRANSACTION_IDS {
            if let Some(b) = read_from(&path, tid) {
                *FOUND.lock() = Some((path, tid));
                return Some(b);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_match_the_openrazer_layout() {
        let r = request(0x1F, BATTERY, 0x02);
        assert_eq!((r[1], r[5], r[6], r[7]), (0x1F, 0x02, 0x07, 0x80));
        // CRC = XOR of bytes 2..87: 0x02 ^ 0x07 ^ 0x80.
        assert_eq!(r[88], 0x02 ^ 0x07 ^ 0x80);
        assert_eq!(r.len(), 90);
    }

    #[test]
    fn only_successful_matching_answers_count() {
        let mut resp = [0u8; REPORT_LEN];
        resp[0] = 0x02;
        resp[6] = 0x07;
        resp[7] = 0x80;
        resp[9] = 255;
        assert_eq!(answer(&resp, BATTERY).map(|a| a[1]), Some(255));
        assert!(answer(&resp, CHARGING).is_none(), "another command's answer");
        resp[0] = 0x01; // busy
        assert!(answer(&resp, BATTERY).is_none());
        assert!(answer(&[0x02; 10], BATTERY).is_none(), "too short");
    }

    #[test]
    fn battery_byte_becomes_a_rounded_percent() {
        assert_eq!(percent(255), 100);
        assert_eq!(percent(0), 0);
        assert_eq!(percent(128), 50);
        assert_eq!(percent(51), 20);
    }
}
