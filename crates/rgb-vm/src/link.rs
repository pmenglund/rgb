//! GBVM link packets and the cooperative master/slave exchange.
use super::{Cartridge, Error, Stream, Vm};
const READY: u8 = 0x55;
const IDLE: u8 = 0x66;

#[repr(C)]
pub struct Link {
    pub mode: u8,
    pub exchange: u8,
    pub packet: [u8; 32],
    pub sent: u8,
    pub received: u8,
    pub status: u8,
    next_receive: bool,
    acknowledged: bool,
    tx_pos: u8,
    tx_len: u8,
    rx_pos: u8,
    rx_left: u8,
}
impl Link {
    pub const EMPTY: Self = Self {
        mode: 0,
        exchange: 15,
        packet: [0; 32],
        sent: 0,
        received: 0,
        status: 0,
        next_receive: false,
        acknowledged: false,
        tx_pos: 0,
        tx_len: 0,
        rx_pos: 0,
        rx_left: 0,
    };

    /// Call on serial transfer completion with the incoming SB byte.
    pub fn complete(&mut self, cart: &mut impl Cartridge, byte: u8) -> Result<(), Error> {
        match self.status {
            1 => {
                let status = if byte != READY {
                    4
                } else if self.next_receive {
                    2
                } else {
                    0
                };
                self.next_receive = false;
                self.acknowledged = true;
                self.arm(cart, if status == 2 { READY } else { IDLE }, status)
            }
            2 => {
                if self.rx_left == 0 {
                    self.rx_left = byte;
                    self.rx_pos = 0;
                } else {
                    if let Some(dest) = self.packet.get_mut(usize::from(self.rx_pos)) {
                        *dest = byte;
                    }
                    self.rx_pos = self.rx_pos.wrapping_add(1);
                    self.rx_left -= 1;
                    if self.rx_left == 0 {
                        self.received = 1;
                        return self.arm(cart, IDLE, 0);
                    }
                }
                self.arm(cart, READY, 2)
            }
            _ => Ok(()),
        }
    }
    // Game frame and interrupt callbacks can run in any ROM bank.
    fn arm(&mut self, cart: &mut impl Cartridge, data: u8, status: u8) -> Result<(), Error> {
        self.status = status;
        if cart.serial_start(data, status == 1) {
            Ok(())
        } else {
            Err(Error::UnmappedAddress(0xff02))
        }
    }
    /// Poll for a completed transfer when the application uses a frame loop
    /// instead of calling complete() from a serial interrupt handler.
    pub fn poll(&mut self, cart: &mut impl Cartridge) -> Result<(), Error> {
        if matches!(self.status, 1 | 2)
            && cart
                .read_memory(0xff02)
                .ok_or(Error::UnmappedAddress(0xff02))?
                & 128
                == 0
        {
            let byte = cart
                .read_memory(0xff01)
                .ok_or(Error::UnmappedAddress(0xff01))?;
            self.complete(cart, byte)?;
        }
        self.update(cart)
    }
    /// Service serial acknowledgments once per game update.
    pub fn update(&mut self, cart: &mut impl Cartridge) -> Result<(), Error> {
        if self.status == 4 {
            self.mode = 0;
            self.rx_left = 0;
            self.tx_len = 0;
            self.status = 0;
        } else if self.acknowledged {
            if self.tx_pos < self.tx_len {
                self.acknowledged = false;
                self.next_receive = self.tx_pos + 1 == self.tx_len;
                let byte = self.packet[usize::from(self.tx_pos)];
                self.tx_pos += 1;
                self.arm(cart, byte, 1)?;
            } else {
                self.sent = 1;
            }
        }
        Ok(())
    }
}
impl Vm {
    pub fn link(&self) -> &Link {
        &self.link
    }
    pub fn link_mut(&mut self) -> &mut Link {
        &mut self.link
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        inline(never),
        link_section = ".rgb.peripherals"
    )]
    fn link_banked(&mut self, op: u8, s: &mut Stream<'_, impl Cartridge>) -> Result<bool, Error> {
        if op == 0x6c {
            self.link.mode = s.byte()?;
            self.link.exchange = 15;
            if self.link.mode == 2 {
                self.link.arm(s.cart, READY, 2)?;
            }
            return Ok(false);
        }
        let len = s.byte()?.min(32);
        let dest = s.word()? as i16;
        let source = s.word()? as i16;
        if self.link.mode == 0 {
            self.link.exchange = 15;
            return Ok(false);
        }
        if self.link.exchange == 15 {
            self.link.exchange = 0;
        }
        let master = self.link.mode == 1;
        let stage = match self.link.mode {
            1 => [1, 2, 4, 8],
            2 => [4, 8, 1, 2],
            _ => return Ok(true),
        }
        .into_iter()
        .find(|stage| self.link.exchange & stage == 0)
        .unwrap_or(0);
        match stage {
            1 => {
                if master {
                    self.link.sent = 0;
                    self.link.received = 0;
                }
                if len != 0 {
                    let start = self.span(source, u16::from(len).div_ceil(2))?;
                    for i in 0..len {
                        self.link.packet[usize::from(i)] = self
                            .read_word(start.offset(u16::from(i / 2)))
                            .to_le_bytes()[usize::from(i % 2)];
                    }
                }
                self.link.tx_len = len;
                self.link.tx_pos = 0;
                self.link.acknowledged = false;
                self.link.arm(s.cart, len, 1)?;
                self.link.sent = u8::from(len == 0);
            }
            2 if self.link.sent == 0 => return Ok(true),
            4 if master && self.link.received == 0 => return Ok(true),
            4 if !master => {
                self.link.sent = 0;
                self.link.received = 0;
            }
            8 => {
                if !master && self.link.received == 0 {
                    return Ok(true);
                }
                if len != 0 {
                    let start = self.span(dest, u16::from(len).div_ceil(2))?;
                    for i in 0..len {
                        let slot = start.offset(u16::from(i / 2));
                        let mut bytes = self.read_word(slot).to_le_bytes();
                        bytes[usize::from(i % 2)] = self.link.packet[usize::from(i)];
                        self.store_word(slot, u16::from_le_bytes(bytes));
                    }
                }
            }
            _ => {}
        }
        self.link.exchange |= stage;
        Ok(self.link.exchange != 15)
    }

    pub(super) fn link_step(
        &mut self,
        op: u8,
        s: &mut Stream<'_, impl Cartridge>,
    ) -> Result<bool, Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = s.cart.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe { banks.run(7, || self.link_banked(op, s)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.link_banked(op, s)
    }
}
