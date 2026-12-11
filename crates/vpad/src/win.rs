//! The control device on Windows: SetupDi enumeration, CreateFileW, DeviceIoControl, mirroring
//! client.cpp's `connect` and `issue`.

use std::ptr;

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_ITEMS, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE,
    INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, OPEN_EXISTING, SECURITY_CONTEXT_TRACKING, SECURITY_IMPERSONATION,
    SECURITY_SQOS_PRESENT,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::core::GUID;

use crate::VpadError;
use crate::protocol::{self, QueryInfo, win32};

const GUID: GUID = {
    let (data1, data2, data3, data4) = protocol::INTERFACE_GUID;
    GUID { data1, data2, data3, data4 }
};

/// An open control handle. Closing it makes the driver free every slot it created.
pub struct Device {
    handle: HANDLE,
}

// SAFETY: a file handle may be used and closed from any thread; `Driver` is used from one
// thread at a time (`&mut self` everywhere).
unsafe impl Send for Device {}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: `handle` came from CreateFileW and is closed exactly once.
        unsafe { CloseHandle(self.handle) };
    }
}

impl Device {
    /// Issue one METHOD_BUFFERED IOCTL; the Win32 error on failure, with
    /// `ERROR_INVALID_USER_BUFFER` reported as `ERROR_REVISION_MISMATCH` (client.cpp `issue`).
    pub fn ioctl(&mut self, code: u32, input: &[u8], output: &mut [u8]) -> Result<usize, u32> {
        let mut bytes = 0u32;
        // SAFETY: both buffers outlive the synchronous call and their lengths are passed with them.
        let ok = unsafe {
            DeviceIoControl(
                self.handle,
                code,
                input.as_ptr().cast(),
                input.len() as u32,
                if output.is_empty() { ptr::null_mut() } else { output.as_mut_ptr().cast() },
                output.len() as u32,
                &mut bytes,
                ptr::null_mut(),
            )
        };
        if ok == 0 {
            // SAFETY: plain FFI call.
            let error = unsafe { GetLastError() };
            return Err(if error == win32::ERROR_INVALID_USER_BUFFER { win32::ERROR_REVISION_MISMATCH } else { error });
        }
        Ok(bytes as usize)
    }

    fn handshake(&mut self) -> Result<QueryInfo, u32> {
        let mut response = [0u8; protocol::QUERY_INFO_RESPONSE_SIZE];
        let n = self.ioctl(protocol::IOCTL_QUERY_INFO, &protocol::query_info_request(), &mut response)?;
        QueryInfo::decode(&response[..n]).map_err(|_| win32::ERROR_REVISION_MISMATCH)
    }
}

/// The first present control interface that completes the protocol-2 handshake.
pub fn connect() -> Result<(Device, QueryInfo), VpadError> {
    // SAFETY: GUID is a valid static; the other arguments are optional.
    let devices = unsafe { SetupDiGetClassDevsW(&GUID, ptr::null(), ptr::null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE) };
    if devices == INVALID_HANDLE_VALUE as isize {
        // SAFETY: plain FFI call.
        return Err(protocol::map_connect_error(unsafe { GetLastError() }));
    }
    let result = connect_in(devices);
    // SAFETY: `devices` is a valid list, destroyed once.
    unsafe { SetupDiDestroyDeviceInfoList(devices) };
    result.map_err(protocol::map_connect_error)
}

fn connect_in(devices: isize) -> Result<(Device, QueryInfo), u32> {
    let mut last_error = win32::ERROR_NOT_FOUND;
    for index in 0.. {
        let mut iface = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
        // SAFETY: `iface` is initialised with its cbSize.
        if unsafe { SetupDiEnumDeviceInterfaces(devices, ptr::null(), &GUID, index, &mut iface) } == 0 {
            // SAFETY: plain FFI call.
            let error = unsafe { GetLastError() };
            if error != ERROR_NO_MORE_ITEMS {
                last_error = error;
            }
            break;
        }
        match open(devices, &iface) {
            Ok(found) => return Ok(found),
            Err(error) => last_error = error,
        }
    }
    Err(last_error)
}

fn open(devices: isize, iface: &SP_DEVICE_INTERFACE_DATA) -> Result<(Device, QueryInfo), u32> {
    let mut needed = 0u32;
    // SAFETY: a size query with no output buffer.
    unsafe { SetupDiGetDeviceInterfaceDetailW(devices, iface, ptr::null_mut(), 0, &mut needed, ptr::null_mut()) };
    // SAFETY: plain FFI call.
    let error = unsafe { GetLastError() };
    let header = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
    if error != ERROR_INSUFFICIENT_BUFFER || (needed as usize) < header {
        return Err(error);
    }
    // u64 storage keeps the struct aligned; zeroed so the path is NUL-terminated.
    let mut storage = vec![0u64; (needed as usize).div_ceil(8)];
    let detail = storage.as_mut_ptr().cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
    // SAFETY: `storage` holds at least `needed` >= header bytes, suitably aligned.
    unsafe { (*detail).cbSize = header as u32 };
    // SAFETY: `detail` points at `needed` writable bytes.
    if unsafe { SetupDiGetDeviceInterfaceDetailW(devices, iface, detail, needed, ptr::null_mut(), ptr::null_mut()) } == 0 {
        // SAFETY: plain FFI call.
        return Err(unsafe { GetLastError() });
    }
    // SAFETY: DevicePath is a NUL-terminated wide string inside `storage`, alive for the call.
    let handle = unsafe {
        CreateFileW(
            ptr::addr_of!((*detail).DevicePath).cast(),
            GENERIC_READ | GENERIC_WRITE,
            0,
            ptr::null(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL | SECURITY_SQOS_PRESENT | SECURITY_IMPERSONATION | SECURITY_CONTEXT_TRACKING,
            ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        // SAFETY: plain FFI call.
        return Err(unsafe { GetLastError() });
    }
    let mut device = Device { handle };
    let info = device.handshake()?;
    Ok((device, info))
}
