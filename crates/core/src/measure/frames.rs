//! PresentMon's table of frames, version 2.6 with `--qpc_time_ms`.

use crate::{Error, Result};

/// One picture on the screen. Times in milliseconds of Windows' performance counter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// When the game handed it over.
    pub at: f64,
    /// How long the picture before it stood on the screen.
    pub time: f32,
    pub cpu: f32,
    pub gpu: f32,
}

struct Columns {
    start: usize,
    cpu: usize,
    gpu: usize,
    shown: usize,
    presented: usize,
}

/// `table` may end in the middle of a line: it is read while PresentMon is still writing.
pub fn read(table: &[u8]) -> Result<Vec<Frame>> {
    let text = String::from_utf8_lossy(table);
    let text = text.trim_start_matches('\u{feff}');
    let end = text.rfind('\n').unwrap_or(0);
    let mut lines = text[..end].lines();
    let Some(head) = lines.next() else { return Ok(Vec::new()) };
    let columns = columns(head)?;
    let rows: Vec<Vec<Option<f64>>> = lines.map(|line| numbers(line, &columns)).collect();
    // What the player sees counts. Without display data (rare drivers) the hand-over has to do
    let is_shown = rows.iter().any(|row| row[3].is_some());
    let time = if is_shown { 3 } else { 4 };
    let frames = rows.iter().filter_map(|row| {
        let (start, cpu) = (row[0]?, row[1]?);
        let gpu = row[2].unwrap_or(0.0);
        Some(Frame { at: start + cpu, time: row[time]? as f32, cpu: cpu as f32, gpu: gpu as f32 })
    });
    Ok(frames.filter(|f| f.time > 0.0 && f.time.is_finite()).collect())
}

fn columns(head: &str) -> Result<Columns> {
    let find = |name: &str| {
        head.split(',')
            .position(|column| column.trim() == name)
            .ok_or_else(|| Error::Invalid(format!("PresentMon's table has no column {name}")))
    };
    Ok(Columns {
        start: find("CPUStartQPCTimeInMs")?,
        cpu: find("MsCPUBusy")?,
        gpu: find("MsGPUBusy")?,
        shown: find("MsBetweenDisplayChange")?,
        presented: find("MsBetweenPresents")?,
    })
}

fn numbers(line: &str, columns: &Columns) -> Vec<Option<f64>> {
    let cells: Vec<&str> = line.split(',').collect();
    [columns.start, columns.cpu, columns.gpu, columns.shown, columns.presented]
        .iter()
        .map(|at| cells.get(*at)?.trim().parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "\u{feff}Application,ProcessID,MsBetweenPresents,MsBetweenDisplayChange,CPUStartQPCTimeInMs,MsCPUBusy,MsGPUBusy\n";

    #[test]
    fn reads_what_was_shown() {
        let table = format!(
            "{HEAD}Borderlands4.exe,1,16.6,NA,1000.0,5.0,NA\nBorderlands4.exe,1,16.7,33.4,1016.7,6.0,9.5\n\
             Borderlands4.exe,1,16.7,16.6,1033.4,6.0,9.5\nBorderlands4.exe,1,1"
        );
        let frames = read(table.as_bytes()).unwrap();
        assert_eq!(frames.len(), 2, "the first was dropped, the last is cut off");
        assert_eq!(frames[0], Frame { at: 1022.7, time: 33.4, cpu: 6.0, gpu: 9.5 });
    }

    #[test]
    fn falls_back_to_the_hand_over() {
        let table = format!("{HEAD}x,1,16.6,NA,1000.0,5.0,NA\nx,1,16.7,NA,1016.7,6.0,9.5\n");
        let times: Vec<f32> = read(table.as_bytes()).unwrap().iter().map(|f| f.time).collect();
        assert_eq!(times, [16.6, 16.7]);
    }

    #[test]
    fn says_when_the_table_is_another_one() {
        assert!(read(b"Application,Foo\nx,1\n").is_err());
        assert!(read(b"").unwrap().is_empty() && read(HEAD.as_bytes()).unwrap().is_empty());
    }
}
