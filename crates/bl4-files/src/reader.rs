//! A byte reader that answers "too short" instead of panicking.

pub(crate) struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

type Read<T> = std::result::Result<T, String>;

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn at(data: &'a [u8], pos: usize) -> Self {
        Self { data, pos }
    }

    pub fn left(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    pub fn take(&mut self, n: usize) -> Read<&'a [u8]> {
        let end = self.pos.checked_add(n).filter(|end| *end <= self.data.len());
        let Some(end) = end else {
            return Err(format!("ends early: {n} bytes wanted at {}, {} left", self.pos, self.left()));
        };
        let part = &self.data[self.pos..end];
        self.pos = end;
        Ok(part)
    }

    pub fn skip(&mut self, n: usize) -> Read<()> {
        self.take(n).map(|_| ())
    }

    pub fn u8(&mut self) -> Read<u8> {
        Ok(self.take(1)?[0])
    }

    pub fn u32(&mut self) -> Read<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn i32(&mut self) -> Read<i32> {
        Ok(self.u32()? as i32)
    }

    pub fn u64(&mut self) -> Read<u64> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
    }

    /// Unreal's string: a length (negative = UTF-16) including the terminating zero.
    pub fn fstring(&mut self) -> Read<String> {
        const LONGEST: usize = 64 * 1024;
        let n = self.i32()?;
        let chars = n.unsigned_abs() as usize;
        if chars > LONGEST {
            return Err(format!("text of {chars} characters"));
        }
        let text = if n < 0 {
            let raw = self.take(chars * 2)?;
            let wide: Vec<u16> =
                raw.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
            String::from_utf16_lossy(&wide)
        } else {
            self.take(chars)?.iter().map(|b| char::from(*b)).collect()
        };
        Ok(text.trim_end_matches('\0').to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_file_is_an_error_and_not_a_panic() {
        assert!(Reader::new(&[1, 2]).u32().is_err());
        assert!(Reader::at(&[1, 2], 99).u8().is_err());
        assert!(Reader::new(&[0xff, 0xff, 0xff, 0x7f, b'a']).fstring().is_err(), "a length of two billion");
        assert!(Reader::new(&[0, 0, 0, 0x80]).fstring().is_err(), "the smallest negative length");
    }

    #[test]
    fn reads_both_kinds_of_text() {
        assert_eq!(Reader::new(b"\x03\0\0\0ab\0").fstring().unwrap(), "ab");
        assert_eq!(Reader::new(b"\xfe\xff\xff\xffa\0\0\0").fstring().unwrap(), "a");
        assert_eq!(Reader::new(b"\0\0\0\0").fstring().unwrap(), "");
    }
}
