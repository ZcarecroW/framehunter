//! Windows' performance counter, the clock PresentMon writes.

use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;

/// Milliseconds of the performance counter.
pub fn now() -> f64 {
    let (mut count, mut frequency) = (0, 0);
    // SAFETY: plain out-parameters; both calls cannot fail since Windows XP.
    unsafe {
        let _ = QueryPerformanceCounter(&mut count);
        let _ = QueryPerformanceFrequency(&mut frequency);
    }
    count as f64 * 1000.0 / frequency.max(1) as f64
}

/// What to add to a FILETIME (in milliseconds) to get the performance counter.
pub fn from_file_time() -> f64 {
    // SAFETY: no parameters.
    let time = unsafe { GetSystemTimePreciseAsFileTime() };
    let time = u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    now() - file_time_ms(time as i64)
}

pub fn file_time_ms(time: i64) -> f64 {
    time as f64 / 10_000.0
}
