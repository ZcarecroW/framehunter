//! Direct3D's own report of every shader the driver builds: provider `Microsoft-Windows-Direct3D12`, events
//! `CreatePipelineStateObject` start and stop - the same source PresentMon's big package uses.
//!
//! Needs membership in "Performance Log Users"; without it there is no such record and causes stay an estimate.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ferrisetw::GUID;
use ferrisetw::provider::Provider;
use ferrisetw::trace::UserTrace;

use super::analysis::Compile;
use super::clock;
use crate::{Error, Result};

const DIRECT3D12: u128 = 0x5d80_87dd_3a9b_4f56_90df_4919_6cdc_4f11;
const KEYWORD: u64 = 0x400;
const START: u16 = 155;
const STOP: u16 = 156;
const NAME: &str = "FrameHunter shaders";
/// Shorter ones come out of the cache and hold nothing up.
const SHORTEST_MS: f64 = 1.0;

#[derive(Default)]
struct Seen {
    open: HashMap<GUID, f64>,
    done: Vec<(u32, Compile)>,
}

pub struct ShaderWatch {
    trace: UserTrace,
    seen: Arc<Mutex<Seen>>,
}

impl ShaderWatch {
    pub fn start() -> Result<Self> {
        let seen = Arc::new(Mutex::new(Seen::default()));
        let shift = clock::from_file_time();
        let watch = seen.clone();
        let provider = Provider::by_guid(GUID::from_u128(DIRECT3D12))
            .any(KEYWORD)
            .add_callback(move |event, _| {
                let at = clock::file_time_ms(event.raw_timestamp()) + shift;
                let Ok(mut seen) = watch.lock() else { return };
                match event.event_id() {
                    START => _ = seen.open.insert(event.activity_id(), at),
                    STOP => {
                        if let Some(from) = seen.open.remove(&event.activity_id())
                            && at - from >= SHORTEST_MS
                        {
                            seen.done.push((event.process_id(), Compile { from, to: at }));
                        }
                    }
                    _ => {}
                }
            })
            .build();
        // A session of ours that a crash left behind would block the name
        let trace = UserTrace::new()
            .named(NAME.into())
            .stop_if_exist(true)
            .enable(provider)
            .start_and_process()
            .map_err(|e| Error::Invalid(format!("shader builds cannot be watched: {e:?}")))?;
        Ok(Self { trace, seen })
    }

    /// Ends the watch. `process`: only what this program built.
    pub fn stop(self, process: Option<u32>) -> Vec<Compile> {
        if let Err(error) = self.trace.stop() {
            log::warn!("the shader watch did not end cleanly: {error:?}");
        }
        let seen = std::mem::take(&mut *self.seen.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        seen.done.into_iter().filter(|(id, _)| process.is_none_or(|p| p == *id)).map(|(_, c)| c).collect()
    }
}
