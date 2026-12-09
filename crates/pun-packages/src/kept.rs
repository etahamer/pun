/// The encoding of what Pun keeps in its cache: little-endian `u32` counts and lengths, a tag byte before each
/// choice.
pub(crate) struct Writer(pub(crate) Vec<u8>);

impl Writer {
    pub(crate) fn byte(&mut self, b: u8) {
        self.0.push(b);
    }

    pub(crate) fn count(&mut self, n: usize) -> Option<()> {
        self.0
            .extend_from_slice(&u32::try_from(n).ok()?.to_le_bytes());
        Some(())
    }

    pub(crate) fn str(&mut self, s: &str) -> Option<()> {
        self.count(s.len())?;
        self.0.extend_from_slice(s.as_bytes());
        Some(())
    }

    pub(crate) fn opt(&mut self, s: Option<&str>) -> Option<()> {
        match s {
            None => self.byte(0),
            Some(s) => {
                self.byte(1);
                self.str(s)?;
            }
        }
        Some(())
    }

    pub(crate) fn result(&mut self, r: std::result::Result<&str, &str>) -> Option<()> {
        let (tag, s) = match r {
            Ok(s) => (0, s),
            Err(s) => (1, s),
        };
        self.byte(tag);
        self.str(s)
    }
}

pub(crate) struct Reader<'a>(pub(crate) &'a [u8]);

impl Reader<'_> {
    pub(crate) fn take(&mut self, n: usize) -> Option<&[u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    pub(crate) fn byte(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    pub(crate) fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    pub(crate) fn str(&mut self) -> Option<String> {
        let n = self.u32()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }

    #[expect(
        clippy::option_option,
        reason = "None: not a choice; Some(None): no string"
    )]
    pub(crate) fn opt(&mut self) -> Option<Option<String>> {
        match self.byte()? {
            0 => Some(None),
            1 => Some(Some(self.str()?)),
            _ => None,
        }
    }

    pub(crate) fn result(&mut self) -> Option<std::result::Result<String, String>> {
        match self.byte()? {
            0 => Some(Ok(self.str()?)),
            1 => Some(Err(self.str()?)),
            _ => None,
        }
    }
}
