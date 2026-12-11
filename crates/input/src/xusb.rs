//! The XUSB device interfaces behind XInput (Windows): every Xbox-class pad, real (xusb22, GIP)
//! or virtual (xinputhid over libvirtualgamepad's VHF device, ViGEm's emulated X360), with the
//! XInput user index its LED shows. IOCTL layouts follow xinput1_4 (see OpenXinput).

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_Device_Interface_List_SizeW, CM_Get_Device_Interface_ListW, CR_BUFFER_SMALL,
    CR_SUCCESS,
};
use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::core::GUID;

use crate::virtual_filter::{XusbPad, is_virtual_interface, user_index_from_led};

/// GUID_DEVINTERFACE_XUSB.
const XUSB_INTERFACE: GUID = GUID::from_u128(0xEC87F1E3_C13B_4100_B5F7_8B84D54260CB);
const IOCTL_GET_INFORMATION: u32 = 0x8000_6000;
const IOCTL_GET_LED_STATE: u32 = 0x8000_E008;
/// XUSB protocol 1.1, the first with LED state.
const XUSB_1_1: u16 = 0x0101;

/// Every pad on every present XUSB interface.
pub fn pads() -> Vec<XusbPad> {
    let mut pads = Vec::new();
    for path in interfaces() {
        let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
        // SAFETY: `wide` is NUL-terminated and outlives the call.
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            continue;
        }
        let is_virtual = is_virtual_interface(&path);
        if let Some(info) = ioctl::<12>(handle, IOCTL_GET_INFORMATION, &[]) {
            let version = u16::from_le_bytes([info[0], info[1]]);
            let (vid, pid) = (u16::from_le_bytes([info[8], info[9]]), u16::from_le_bytes([info[10], info[11]]));
            // Byte 4 bit 7 marks an interface with no pads (xinput1_4 skips it).
            let count = if info[4] & 0x80 != 0 { 0 } else { info[2] };
            for device in 0..count {
                let led = (version >= XUSB_1_1)
                    .then(|| ioctl::<3>(handle, IOCTL_GET_LED_STATE, &[XUSB_1_1 as u8, (XUSB_1_1 >> 8) as u8, device]))
                    .flatten();
                let user_index = led.and_then(|out| user_index_from_led(out[2]));
                pads.push(XusbPad { vid, pid, user_index, is_virtual });
            }
        }
        // SAFETY: `handle` came from CreateFileW and is closed once.
        unsafe { CloseHandle(handle) };
    }
    pads
}

/// Send `input` and read exactly `N` bytes back.
fn ioctl<const N: usize>(handle: HANDLE, code: u32, input: &[u8]) -> Option<[u8; N]> {
    let mut out = [0u8; N];
    let mut returned = 0u32;
    // SAFETY: both buffers are valid for their stated lengths; the call is synchronous.
    let ok = unsafe {
        DeviceIoControl(
            handle,
            code,
            input.as_ptr().cast(),
            input.len() as u32,
            out.as_mut_ptr().cast(),
            N as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    (ok != 0 && returned as usize == N).then_some(out)
}

/// The present XUSB interface paths.
fn interfaces() -> Vec<String> {
    loop {
        let mut len = 0u32;
        // SAFETY: `len` is a valid out pointer; the GUID outlives the call.
        if unsafe { CM_Get_Device_Interface_List_SizeW(&mut len, &XUSB_INTERFACE, std::ptr::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) }
            != CR_SUCCESS
        {
            return Vec::new();
        }
        let mut buf = vec![0u16; len as usize];
        // SAFETY: `buf` holds `len` u16s.
        match unsafe {
            CM_Get_Device_Interface_ListW(&XUSB_INTERFACE, std::ptr::null(), buf.as_mut_ptr(), len, CM_GET_DEVICE_INTERFACE_LIST_PRESENT)
        } {
            CR_SUCCESS => {
                return buf.split(|&c| c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect();
            }
            // An interface arrived between the two calls.
            CR_BUFFER_SMALL => continue,
            _ => return Vec::new(),
        }
    }
}
