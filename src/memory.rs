use anyhow::{Result, anyhow};
use log::{info, warn, error};
use winapi::um::memoryapi::{ReadProcessMemory, VirtualQueryEx};
use winapi::um::winnt::{MEMORY_BASIC_INFORMATION, PAGE_READWRITE};
use winapi::shared::ntdef::HANDLE;
use std::ptr;

pub struct MemoryReader {
    process_handle: HANDLE,
}

impl MemoryReader {
    pub fn new(process_handle: HANDLE) -> Self {
        Self {
            process_handle,
        }
    }

    pub fn read<T>(&self, address: usize) -> Result<T>
    where
        T: Copy + std::fmt::Debug,
    {
        unsafe {
            let mut value: T = std::mem::zeroed();
            
            let result = ReadProcessMemory(
                self.process_handle,
                address as *const _,
                &mut value as *mut _ as *mut _,
                std::mem::size_of::<T>(),
                ptr::null_mut(),
            );

            if result == 0 {
                let error_code = winapi::um::errhandlingapi::GetLastError();
                return Err(anyhow!(
                    "Failed to read memory at address 0x{:X}, error code: {}", 
                    address, error_code
                ));
            }

            Ok(value)
        }
    }

    pub fn read_string(&self, address: usize, max_length: usize) -> Result<String> {
        unsafe {
            let mut buffer = vec![0u8; max_length];
            
            let result = ReadProcessMemory(
                self.process_handle,
                address as *const _,
                buffer.as_mut_ptr() as *mut _,
                max_length,
                ptr::null_mut(),
            );

            if result == 0 {
                return Err(anyhow!("Failed to read string at address 0x{:X}", address));
            }

            // Find null terminator
            if let Some(null_pos) = buffer.iter().position(|&b| b == 0) {
                buffer.truncate(null_pos);
            }

            Ok(String::from_utf8(buffer)?)
        }
    }

    pub fn read_bytes(&self, address: usize, size: usize) -> Result<Vec<u8>> {
        unsafe {
            let mut buffer = vec![0u8; size];
            
            let result = ReadProcessMemory(
                self.process_handle,
                address as *const _,
                buffer.as_mut_ptr() as *mut _,
                size,
                ptr::null_mut(),
            );

            if result == 0 {
                return Err(anyhow!("Failed to read bytes at address 0x{:X}", address));
            }

            Ok(buffer)
        }
    }

    pub fn scan_pattern(&self, pattern: &[u8], mask: &[u8], start_address: usize, end_address: usize) -> Result<Vec<usize>> {
        let mut results = Vec::new();
        let mut current_address = start_address;

        while current_address < end_address {
            // Check if memory is readable
            let mut mbi: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
            let query_result = unsafe {
                VirtualQueryEx(
                    self.process_handle,
                    current_address as *const _,
                    &mut mbi,
                    std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
                )
            };

            if query_result != 0 && mbi.State == winapi::um::winnt::MEM_COMMIT && 
               mbi.Protect & PAGE_READWRITE != 0 {
                
                let region_size = mbi.RegionSize as usize;
                let region_end = (current_address + region_size).min(end_address);
                
                // Read the entire region
                if let Ok(data) = self.read_bytes(current_address, region_end - current_address) {
                    // Search for pattern
                    for i in 0..=(data.len() - pattern.len()) {
                        let mut found = true;
                        
                        for (j, &pattern_byte) in pattern.iter().enumerate() {
                            if mask[j] != b'?' && data[i + j] != pattern_byte {
                                found = false;
                                break;
                            }
                        }
                        
                        if found {
                            results.push(current_address + i);
                        }
                    }
                }
                
                current_address += region_size;
            } else {
                current_address += mbi.RegionSize as usize;
            }
        }

        Ok(results)
    }
}
