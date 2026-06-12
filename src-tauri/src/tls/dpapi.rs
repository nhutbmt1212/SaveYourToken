use anyhow::{anyhow, Result};

#[cfg(windows)]
pub fn protect_bytes(data: &[u8]) -> Result<Vec<u8>> {
    use std::ptr::null_mut;
    use winapi::um::dpapi::CryptProtectData;
    use winapi::um::wincrypt::DATA_BLOB;

    let mut input = DATA_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = DATA_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };

    let ok = unsafe {
        CryptProtectData(
            &mut input,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            0,
            &mut output,
        )
    };

    if ok == 0 {
        return Err(anyhow!("CryptProtectData failed"));
    }

    let protected = unsafe {
        std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec()
    };
    unsafe { winapi::um::winbase::LocalFree(output.pbData as *mut _) };
    Ok(protected)
}

#[cfg(windows)]
pub fn unprotect_bytes(data: &[u8]) -> Result<Vec<u8>> {
    use std::ptr::null_mut;
    use winapi::um::dpapi::CryptUnprotectData;
    use winapi::um::wincrypt::DATA_BLOB;

    let mut input = DATA_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr() as *mut u8,
    };
    let mut output = DATA_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };

    let ok = unsafe {
        CryptUnprotectData(
            &mut input,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            0,
            &mut output,
        )
    };

    if ok == 0 {
        return Err(anyhow!("CryptUnprotectData failed"));
    }

    let unprotected = unsafe {
        std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec()
    };
    unsafe { winapi::um::winbase::LocalFree(output.pbData as *mut _) };
    Ok(unprotected)
}

#[cfg(not(windows))]
pub fn protect_bytes(data: &[u8]) -> Result<Vec<u8>> {
    Ok(data.to_vec())
}

#[cfg(not(windows))]
pub fn unprotect_bytes(data: &[u8]) -> Result<Vec<u8>> {
    Ok(data.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpapi_roundtrip_returns_original_bytes() {
        let original = b"local root ca private key";
        let protected = protect_bytes(original).expect("protect bytes");
        assert_ne!(protected, original);
        let unprotected = unprotect_bytes(&protected).expect("unprotect bytes");
        assert_eq!(unprotected, original);
    }
}
