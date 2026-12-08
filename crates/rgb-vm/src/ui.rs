//! Overlay positioning, scroll configuration, and DMG display controls.
use super::{Cartridge, Error, Stream, Vm};
use rgb_hal::Register;

#[repr(C, packed)]
pub struct Ui {
    pub x: u8,
    pub dest_x: u8,
    pub y: u8,
    pub dest_y: u8,
    pub speed: u8,
    pub in_speed: u8,
    pub out_speed: u8,
    pub render_base: u16,
    pub scroll_address: u16,
    pub scroll_width: u8,
    pub scroll_height: u8,
    pub scroll_fill: u8,
    pub sound_mask: u8,
    pub sound_bank: u8,
    pub sound_address: u16,
    pub hide_sprites: u8,
    pub text_direction: u8,
    pub text: [u8; 256],
    pub text_fill: u8,
}
impl Ui {
    pub const EMPTY: Self = Self {
        x: 0,
        dest_x: 0,
        y: 0,
        dest_y: 0,
        speed: 0,
        in_speed: 0,
        out_speed: 0,
        render_base: 0,
        scroll_address: 0,
        scroll_width: 0,
        scroll_height: 0,
        scroll_fill: 0,
        sound_mask: 0,
        sound_bank: 0,
        sound_address: 0,
        hide_sprites: 0,
        text_direction: 0,
        text: [0; 256],
        text_fill: 0,
    };
    pub fn state_bytes(&self) -> [u8; 19] {
        let [rl, rh] = self.render_base.to_le_bytes();
        let [sl, sh] = self.scroll_address.to_le_bytes();
        let [al, ah] = self.sound_address.to_le_bytes();
        [
            self.x,
            self.dest_x,
            self.y,
            self.dest_y,
            self.speed,
            self.in_speed,
            self.out_speed,
            rl,
            rh,
            sl,
            sh,
            self.scroll_width,
            self.scroll_height,
            self.scroll_fill,
            self.sound_mask,
            self.sound_bank,
            al,
            ah,
            self.hide_sprites,
        ]
    }
}

pub(super) fn read_lcdc(cart: &impl Cartridge) -> Result<u8, Error> {
    cart.read_register(Register::LcdControl)
        .ok_or(Error::UnavailableRegister(Register::LcdControl))
}
fn write_register(cart: &mut impl Cartridge, reg: Register, value: u8) -> Result<(), Error> {
    if cart.write_register(reg, value) {
        Ok(())
    } else {
        Err(Error::UnavailableRegister(reg))
    }
}

pub(super) fn map_address(lcdc: u8, window: bool) -> u16 {
    if lcdc & if window { 0x40 } else { 0x08 } == 0 {
        0x9800
    } else {
        0x9c00
    }
}

impl Vm {
    pub fn ui(&self) -> &Ui {
        &self.ui
    }
    pub fn ui_mut(&mut self) -> &mut Ui {
        &mut self.ui
    }

    #[cfg_attr(
        all(feature = "native-sm83", target_arch = "sm83"),
        link_section = ".rgb.engine"
    )]
    pub(super) fn ui_step(
        &mut self,
        opcode: u8,
        stream: &mut Stream<'_, impl Cartridge>,
    ) -> Result<(), Error> {
        match opcode {
            0x42 | 0x45 => {
                let speed = if opcode == 0x45 { stream.byte()? } else { 0xfd };
                let speed = match speed {
                    0xff => self.ui.in_speed,
                    0xfe => self.ui.out_speed,
                    v => v,
                };
                let y = stream.byte()? << 3;
                let x = stream.byte()? << 3;
                self.ui.dest_x = x;
                self.ui.dest_y = y;
                if speed == 0xfd {
                    self.ui.x = x;
                    self.ui.y = y;
                } else {
                    self.ui.speed = speed;
                }
            }
            0x4e => {
                let color = stream.byte()?;
                let height = stream.byte()?;
                let width = stream.byte()?;
                let y = stream.byte()?;
                let x = stream.byte()?;
                let base = map_address(read_lcdc(stream.cart)?, true);
                self.ui.scroll_address = base + (u16::from(y) << 5) + u16::from(x);
                self.ui.scroll_width = width;
                self.ui.scroll_height = height;
                self.ui.scroll_fill = if color != 0 { 0xc9 } else { 0xca };
            }
            0x51 | 0x5d => {
                let mode = stream.byte()?;
                let bit = if opcode == 0x51 { 2 } else { 4 };
                let prior = read_lcdc(stream.cart)?;
                let next = if mode != 0 { prior | bit } else { prior & !bit };
                write_register(stream.cart, Register::LcdControl, next)?;
                if opcode == 0x51 {
                    self.ui.hide_sprites = mode;
                }
            }
            0x63 => {
                let volume = stream.byte()?;
                write_register(stream.cart, Register::MasterVolume, volume)?;
            }
            0x85 => {
                let window = stream.byte()? != 0;
                self.ui.render_base = map_address(read_lcdc(stream.cart)?, window);
            }
            0x8b => {
                let mask = stream.byte()?;
                let address = stream.word()?;
                let bank = stream.byte()?;
                self.ui.sound_mask = mask;
                self.ui.sound_bank = bank;
                self.ui.sound_address = address;
            }
            _ => return Err(Error::UnsupportedOpcode(opcode)),
        }
        Ok(())
    }
}
