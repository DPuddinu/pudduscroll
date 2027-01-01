pub(crate) fn platform_profile(device: Option<&str>) -> Option<Vec<u8>> {
    let chosen = device
        .and_then(|device| device.parse::<u32>().ok())
        .filter(|id| *id != 0);
    // Safety: each color space and profile blob is released before the next call or return.
    unsafe {
        let main = CGMainDisplayID();
        let id = chosen.unwrap_or(main);
        copy_icc(id).or_else(|| if id == main { None } else { copy_icc(main) })
    }
}

unsafe fn copy_icc(display: u32) -> Option<Vec<u8>> {
    // Safety: the color space and profile blob created here are released before return. The byte
    // pointer is only read for the length CoreFoundation reports, and those bytes are copied first.
    unsafe {
        let space = CGDisplayCopyColorSpace(display);
        if space.is_null() {
            return None;
        }
        let data = CGColorSpaceCopyICCData(space);
        CFRelease(space);
        if data.is_null() {
            return None;
        }
        let len = CFDataGetLength(data);
        if len <= 0 {
            CFRelease(data);
            return None;
        }
        let ptr = CFDataGetBytePtr(data);
        if ptr.is_null() {
            CFRelease(data);
            return None;
        }
        let bytes = std::slice::from_raw_parts(ptr, len as usize).to_vec();
        CFRelease(data);
        Some(bytes)
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGMainDisplayID() -> u32;
    fn CGDisplayCopyColorSpace(display: u32) -> *mut std::ffi::c_void;
    fn CGColorSpaceCopyICCData(space: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFDataGetBytePtr(data: *mut std::ffi::c_void) -> *const u8;
    fn CFDataGetLength(data: *mut std::ffi::c_void) -> isize;
    fn CFRelease(value: *mut std::ffi::c_void);
}
