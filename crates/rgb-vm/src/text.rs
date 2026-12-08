//! GBVM text formatting with inline argument indices or a banked format string.
use super::{Cartridge, Error, Stream, Vm};

enum Arguments<'a> {
    Inline(usize),
    Stack(&'a [u16]),
}

struct Output {
    bytes: [u8; 256],
    cursor: usize,
}

impl Output {
    fn push(&mut self, byte: u8) -> Result<(), Error> {
        if self.cursor == 255 {
            return Err(Error::TextOverflow);
        }
        self.bytes[self.cursor] = byte;
        self.cursor += 1;
        Ok(())
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.engine"
    )]
    fn number(&mut self, value: i16, mut width: u8, rtl: bool) -> Result<(), Error> {
        let begin = self.cursor;
        if value < 0 {
            self.push(b'-')?;
            width = width.saturating_sub(1);
        }
        let mut number = value.unsigned_abs();
        let mut digits = [0; 5];
        let mut len = 0usize;
        loop {
            digits[len] = (number % 10) as u8 + b'0';
            len += 1;
            number /= 10;
            if number == 0 {
                break;
            }
        }
        let count = if width == 0 { len } else { usize::from(width) };
        for i in (0..count).rev() {
            self.push(if i < len { digits[i] } else { b'0' })?;
        }
        if rtl {
            self.bytes[begin..self.cursor].reverse();
        }
        Ok(())
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.engine"
    )]
    fn format(
        &mut self,
        stream: &mut Stream<'_, impl Cartridge>,
        args: Arguments<'_>,
        rtl: bool,
    ) -> Result<(), Error> {
        let mut consumed = 0;
        let mut ch = stream.byte()?;
        while ch != 0 {
            if ch != b'%' {
                self.push(ch)?;
                ch = stream.byte()?;
                continue;
            }
            ch = stream.byte()?;
            if !matches!(ch, b'D' | b'd' | b't' | b'f' | b'c') {
                self.push(b'%')?;
                if ch == b'%' {
                    ch = stream.byte()?;
                }
                continue;
            }
            let value = match &args {
                Arguments::Inline(count) if consumed < *count => {
                    let at = 254 - 2 * consumed;
                    u16::from_le_bytes([self.bytes[at], self.bytes[at + 1]])
                }
                Arguments::Stack(words) if consumed < words.len() => {
                    words[words.len() - 1 - consumed]
                }
                _ => return Err(Error::MissingTextArgument),
            };
            consumed += 1;
            match ch {
                b'c' => self.push(value as u8)?,
                b't' | b'f' => {
                    let font = ch == b'f';
                    self.push(if font { 2 } else { 1 })?;
                    self.push((value as u8).wrapping_add(if font { 1 } else { 2 }))?;
                }
                _ => {
                    let width = if ch == b'D' {
                        stream.byte()?.wrapping_sub(b'0')
                    } else {
                        0
                    };
                    self.number(value as i16, width, rtl)?;
                }
            }
            ch = stream.byte()?;
        }
        self.bytes[self.cursor] = 0;
        Ok(())
    }
}

impl Vm {
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.engine"
    )]
    pub(super) fn load_text(
        &mut self,
        opcode: u8,
        stream: &mut Stream<'_, impl Cartridge>,
    ) -> Result<(), Error> {
        let count = stream.byte()?;
        let mut output = Output {
            bytes: self.ui.text,
            cursor: 0,
        };
        let rtl = self.ui.text_direction != 0;
        if opcode == 0x40 {
            if count > 128 {
                return Err(Error::TextOverflow);
            }
            for n in 0..usize::from(count) {
                let reference = self.variable(stream.word()?.swap_bytes() as i16)?;
                let at = 254 - n * 2;
                output.bytes[at..at + 2].copy_from_slice(&self.read_word(reference).to_le_bytes());
            }
            output.format(stream, Arguments::Inline(usize::from(count)), rtl)?;
        } else {
            let depth = self.pop_count(count)?;
            let (bank, rest) = self.stack().split_last().ok_or(Error::StackUnderflow)?;
            let (address, args) = rest.split_last().ok_or(Error::StackUnderflow)?;
            let mut data = Stream {
                cart: stream.cart,
                bank: *bank as u8,
                address: *address,
            };
            output.format(&mut data, Arguments::Stack(args), rtl)?;
            self.depth = depth;
        }
        self.ui.text = output.bytes;
        Ok(())
    }
}
