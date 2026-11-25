use base64::{engine::general_purpose, Engine};

#[cfg(windows)]
fn protect_data(plaintext: &[u8]) -> Result<Vec<u8>, String> {
    use winapi::um::dpapi::CryptProtectData;
    use winapi::um::wincrypt::CRYPT_INTEGER_BLOB;
    use winapi::um::winbase::LocalFree;

    unsafe {
        let mut data_in = CRYPT_INTEGER_BLOB {
            cbData: plaintext.len() as u32,
            pbData: plaintext.as_ptr() as *mut u8,
        };
        let mut data_out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };

        let result = CryptProtectData(
            &mut data_in,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
            &mut data_out,
        );

        if result == 0 {
            return Err("CryptProtectData 失败".to_string());
        }

        let protected = std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize).to_vec();

        LocalFree(data_out.pbData as *mut _);

        Ok(protected)
    }
}

#[cfg(windows)]
fn unprotect_data(ciphertext: &[u8]) -> Result<Vec<u8>, String> {
    use winapi::um::dpapi::CryptUnprotectData;
    use winapi::um::wincrypt::CRYPT_INTEGER_BLOB;
    use winapi::um::winbase::LocalFree;

    unsafe {
        let mut data_in = CRYPT_INTEGER_BLOB {
            cbData: ciphertext.len() as u32,
            pbData: ciphertext.as_ptr() as *mut u8,
        };
        let mut data_out = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };

        let result = CryptUnprotectData(
            &mut data_in,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
            &mut data_out,
        );

        if result == 0 {
            return Err("CryptUnprotectData 失败".to_string());
        }

        let plaintext = std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize).to_vec();

        LocalFree(data_out.pbData as *mut _);

        Ok(plaintext)
    }
}

#[cfg(not(windows))]
fn protect_data(plaintext: &[u8]) -> Result<Vec<u8>, String> {
    Ok(plaintext.to_vec())
}

#[cfg(not(windows))]
fn unprotect_data(ciphertext: &[u8]) -> Result<Vec<u8>, String> {
    Ok(ciphertext.to_vec())
}

const DPAPI_PREFIX: &str = "DPAPI:";

pub fn encrypt_password(plaintext: &str) -> Result<String, String> {
    if plaintext.is_empty() {
        return Ok(String::new());
    }
    if plaintext.starts_with(DPAPI_PREFIX) {
        return Ok(plaintext.to_string());
    }
    let protected = protect_data(plaintext.as_bytes())?;
    Ok(format!("{}{}", DPAPI_PREFIX, general_purpose::STANDARD.encode(protected)))
}

pub fn decrypt_password(stored: &str) -> Result<String, String> {
    if stored.is_empty() {
        return Ok(String::new());
    }
    if !stored.starts_with(DPAPI_PREFIX) {
        return Ok(stored.to_string());
    }
    let encoded = &stored[DPAPI_PREFIX.len()..];
    let ciphertext = general_purpose::STANDARD.decode(encoded).map_err(|e| format!("Base64 解码失败: {}", e))?;
    let plaintext = unprotect_data(&ciphertext)?;
    String::from_utf8(plaintext).map_err(|e| format!("UTF-8 解码失败: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let original = "test_password_123";
        let encrypted = encrypt_password(original).unwrap();
        assert!(encrypted.starts_with(DPAPI_PREFIX));
        assert_ne!(encrypted, original);
        let decrypted = decrypt_password(&encrypted).unwrap();
        assert_eq!(decrypted, original);
    }

    #[test]
    fn test_empty_password() {
        let encrypted = encrypt_password("").unwrap();
        assert_eq!(encrypted, "");
        let decrypted = decrypt_password("").unwrap();
        assert_eq!(decrypted, "");
    }

    #[test]
    fn test_plaintext_passthrough() {
        let plaintext = "old_plaintext_password";
        let decrypted = decrypt_password(plaintext).unwrap();
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn test_idempotent_encrypt() {
        let original = "my_secret";
        let encrypted1 = encrypt_password(original).unwrap();
        let encrypted2 = encrypt_password(&encrypted1).unwrap();
        assert_eq!(encrypted1, encrypted2);
    }
}
