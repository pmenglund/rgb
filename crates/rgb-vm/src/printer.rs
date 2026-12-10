//! Game Boy Printer packet framing, status polling and window image transfer.
use super::{ui, Cartridge, Error, Stream, Vm, Word};

const ERROR_MASK: u8 = 0xf0;

#[cfg_attr(
    all(feature = "native-sm83", target_arch = "sm83"),
    link_section = ".rgb.peripherals"
)]
fn send(cart: &mut impl Cartridge, byte: u8) -> Result<u8, Error> {
    cart.serial_exchange(byte)
        .ok_or(Error::UnmappedAddress(0xff01))
}

#[cfg_attr(
    all(feature = "native-sm83", target_arch = "sm83"),
    link_section = ".rgb.peripherals"
)]
fn command(cart: &mut impl Cartridge, code: u8, data: &[u8]) -> Result<u8, Error> {
    let length = data.len() as u16;
    let mut checksum = u16::from(code) + u16::from(length as u8) + (length >> 8);
    for byte in [0x88, 0x33, code, 0, length as u8, (length >> 8) as u8] {
        send(cart, byte)?;
    }
    for &byte in data {
        send(cart, byte)?;
        checksum = checksum.wrapping_add(u16::from(byte));
    }
    for byte in checksum.to_le_bytes() {
        send(cart, byte)?;
    }
    let ack = send(cart, 0)?;
    let status = send(cart, 0)?;
    Ok(if ack == 0x81 { status } else { ERROR_MASK })
}

#[cfg_attr(
    all(feature = "native-sm83", target_arch = "sm83"),
    link_section = ".rgb.peripherals"
)]
fn wait_status(
    cart: &mut impl Cartridge,
    mut timeout: u16,
    mask: u8,
    value: u8,
) -> Result<u8, Error> {
    loop {
        let status = command(cart, 15, &[])?;
        if status & mask == value {
            return Ok(status);
        }
        if timeout == 0 {
            return Ok(ERROR_MASK);
        }
        if status & ERROR_MASK != 0 {
            return Ok(status);
        }
        if !cart.wait_vblank() {
            return Err(Error::MissingFrameClock);
        }
        timeout -= 1;
    }
}

#[cfg_attr(
    all(feature = "native-sm83", target_arch = "sm83"),
    link_section = ".rgb.peripherals"
)]
fn print(cart: &mut impl Cartridge, start: u8, rows: u8, margins: u8) -> Result<u8, Error> {
    let packets = rows / 2;
    if packets == 0 {
        return Ok(0);
    }
    let lcdc = ui::read_lcdc(cart)?;
    let map = ui::map_address(lcdc, true).wrapping_add(u16::from(start) * 32);
    for packet in 0..packets {
        let mut checksum: u16 = 0x86;
        for byte in [0x88, 0x33, 4, 0, 0x80, 2] {
            send(cart, byte)?;
        }
        for row in 0..2 {
            for x in 0..20 {
                let addr = map.wrapping_add(u16::from(packet) * 64 + row * 32 + x);
                let tile = cart
                    .read_vram(0, addr)
                    .ok_or(Error::UnmappedAddress(addr))?;
                let bank = if cart.color_hardware() {
                    (cart
                        .read_vram(1, addr)
                        .ok_or(Error::UnmappedAddress(addr))?
                        >> 3)
                        & 1
                } else {
                    0
                };
                let base = if lcdc & 16 != 0 || tile >= 128 {
                    0x8000
                } else {
                    0x9000
                };
                for offset in 0..16 {
                    let src = base + 16 * u16::from(tile) + offset;
                    let byte = cart
                        .read_vram(bank, src)
                        .ok_or(Error::UnmappedAddress(src))?;
                    send(cart, byte)?;
                    checksum = checksum.wrapping_add(u16::from(byte));
                }
            }
        }
        for byte in [checksum as u8, (checksum >> 8) as u8, 0, 0] {
            send(cart, byte)?;
        }
        let full = (packet + 1) % 9 == 0;
        let last = packet + 1 == packets;
        if full || last {
            command(cart, 4, &[])?;
            command(
                cart,
                2,
                &[1, if last { margins & 15 } else { 0 }, 0xe4, 0x7f],
            )?;
            let mut status = wait_status(cart, 120, 2, 2)?;
            if status & ERROR_MASK == 0 {
                status = wait_status(cart, 1200, 2, 0)?;
            }
            if status & ERROR_MASK != 0 {
                return Ok(status);
            }
            if full {
                command(cart, 1, &[])?;
                status = wait_status(cart, 10, 255, 0)?;
                if status != 0 {
                    return Ok(status);
                }
            }
        }
    }
    command(cart, 15, &[])
}

impl Vm {
    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        inline(never),
        link_section = ".rgb.peripherals"
    )]
    fn printer_banked(
        &mut self,
        op: u8,
        s: &mut Stream<'_, impl Cartridge>,
    ) -> Result<(Word, u16), Error> {
        let (start, rows, margins) = if op == 0x8d {
            let margins = s.byte()?;
            let rows = s.byte()?;
            (s.byte()?, rows, margins)
        } else {
            (s.byte()?, 0, 0)
        };
        let dest = self.variable(s.word()? as i16)?;
        let enabled = s
            .cart
            .serial_interrupt(false)
            .ok_or(Error::UnmappedAddress(0xffff))?;
        let status = if op == 0x8c {
            command(s.cart, 1, &[]).and_then(|_| wait_status(s.cart, u16::from(start), 255, 0))
        } else {
            print(s.cart, start, rows, margins)
        };
        s.cart
            .serial_interrupt(enabled)
            .ok_or(Error::UnmappedAddress(0xffff))?;
        Ok((dest, u16::from(status?)))
    }

    pub(super) fn printer_step(
        &mut self,
        op: u8,
        s: &mut Stream<'_, impl Cartridge>,
    ) -> Result<(Word, u16), Error> {
        #[cfg(all(feature = "native-sm83", target_arch = "sm83"))]
        {
            let banks = s.cart.code_banks().ok_or(Error::UnavailableMapper)?;
            unsafe { banks.run(7, || self.printer_banked(op, s)) }
        }
        #[cfg(not(all(feature = "native-sm83", target_arch = "sm83")))]
        self.printer_banked(op, s)
    }
}
