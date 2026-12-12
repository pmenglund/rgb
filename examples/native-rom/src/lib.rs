#![no_std]
use core::ptr::{addr_of_mut, read_volatile, write_volatile};
use rgb_hal::{Cartridge, RomAddress};
use rgb_target::Mbc5Rom;
use rgb_vm::{native::NativeRuntime, Pass, Vm};

#[no_mangle]
#[link_section = ".text.rrt0"]
static NATIVE_PROGRAM: [u8; 256] = [0; 256];
#[no_mangle]
static mut NATIVE_GFX: [u16; 4] = [0; 4];
#[no_mangle]
static mut NATIVE_WORLD_MAP: [u16; 3] = [0; 3];
#[no_mangle]
static mut NATIVE_ACTOR_HEADS: u16 = 0;
#[no_mangle]
static mut NATIVE_SCENES: u16 = 0;
#[no_mangle]
static mut NATIVE_EXCEPTION: [u8; 5] = [0; 5];
#[no_mangle]
static mut NATIVE_RAM_BANK: u8 = 0;
#[no_mangle]
static mut NATIVE_AUDIO: u16 = 0;
#[no_mangle]
static mut NATIVE_CHANNELS: u16 = 0;
#[no_mangle]
static mut NATIVE_TRACKER: u16 = 0;
#[no_mangle]
static mut NATIVE_AUDIO_TICKS: u8 = 0;
#[no_mangle]
static mut NATIVE_MODAL: [u8; 33] = [0; 33];
#[no_mangle]
static mut NATIVE_DIALOG: u16 = 0;
#[no_mangle]
static mut NATIVE_FONT_TABLE: u16 = 0;
#[no_mangle]
static mut NATIVE_CAMERA: u16 = 0;
#[no_mangle]
static mut NATIVE_PROJECTILES: u16 = 0;
#[no_mangle]
static mut NATIVE_LINK: u16 = 0;
#[no_mangle]
static mut NATIVE_PALETTES: u16 = 0;
#[no_mangle]
static mut NATIVE_UI: u16 = 0;
#[no_mangle]
static mut NATIVE_MUSIC: [u8; 5] = [0; 5];
#[no_mangle]
static mut NATIVE_INPUT: u8 = 0;
#[no_mangle]
static mut NATIVE_EVENT_SLOTS: u16 = 0;
#[no_mangle]
static mut NATIVE_ACTORS: u16 = 0;
#[no_mangle]
static mut NATIVE_STATE: u8 = 0;
#[no_mangle]
static mut NATIVE_RECORD: [u16; 10] = [0; 10];
#[no_mangle]
static mut NATIVE_PASS: u8 = 0;
static mut VM: core::mem::MaybeUninit<Vm> = core::mem::MaybeUninit::uninit();
static mut NATIVE: core::mem::MaybeUninit<NativeRuntime> = core::mem::MaybeUninit::uninit();

struct Rom {
    memory: Mbc5Rom,
    frame: u16,
    modal_pos: u8,
}
impl Cartridge for Rom {
    fn sgb_packet(&mut self, packet: &[u8; 16]) -> bool {
        self.memory.sgb_packet(packet)
    }
    fn music_routine(&mut self, bank: u8, address: u16, tick: u8, ch: u8, param: u8) -> bool {
        self.memory.music_routine(bank, address, tick, ch, param)
    }
    fn serial_start(&mut self, byte: u8, internal: bool) -> bool {
        self.memory.serial_start(byte, internal)
    }
    fn serial_exchange(&mut self, byte: u8) -> Option<u8> {
        self.memory.serial_exchange(byte)
    }
    fn serial_interrupt(&mut self, enabled: bool) -> Option<bool> {
        self.memory.serial_interrupt(enabled)
    }
    fn modal_input(&mut self) -> Option<u8> {
        let samples = core::ptr::addr_of!(NATIVE_MODAL) as *const u8;
        unsafe {
            let len = read_volatile(samples);
            if len == 0 {
                return self.memory.modal_input();
            }
            self.modal_pos = self.modal_pos.saturating_add(1).min(len.min(32));
            Some(read_volatile(samples.add(usize::from(self.modal_pos))))
        }
    }
    fn wait_vblank(&mut self) -> bool {
        self.memory.wait_vblank()
    }
    fn color_hardware(&self) -> bool {
        self.memory.color_hardware()
    }
    fn read_vram(&mut self, b: u8, a: u16) -> Option<u8> {
        self.memory.read_vram(b, a)
    }
    fn write_vram(&mut self, b: u8, a: u16, v: u8) -> bool {
        self.memory.write_vram(b, a, v)
    }

    fn code_banks(&self) -> Option<rgb_hal::CodeBanks> {
        self.memory.code_banks()
    }
    fn debug_break(&mut self, wait: bool) -> bool {
        self.frame = self.frame.wrapping_add(u16::from(wait));
        self.memory.debug_break(wait)
    }
    fn read_memory(&mut self, address: u16) -> Option<u8> {
        self.memory.read_memory(address)
    }
    fn write_memory(&mut self, address: u16, value: u8) -> bool {
        self.memory.write_memory(address, value)
    }

    fn select_ram(&mut self, bank: u8) -> bool {
        self.memory.select_ram(bank)
    }
    fn latch_rtc(&mut self) -> bool {
        self.memory.latch_rtc()
    }
    fn read_ram_port(&self) -> Option<u8> {
        self.memory.read_ram_port()
    }
    fn write_ram_port(&mut self, value: u8) -> bool {
        self.memory.write_ram_port(value)
    }

    fn read_register(&self, register: rgb_hal::Register) -> Option<u8> {
        self.memory.read_register(register)
    }
    fn write_register(&mut self, register: rgb_hal::Register, value: u8) -> bool {
        self.memory.write_register(register, value)
    }

    fn frame_counter(&self) -> Option<u16> {
        Some(self.frame)
    }
    fn read_rom(&mut self, address: RomAddress) -> Option<u8> {
        self.memory.read_rom(address)
    }
    fn fixed_operands<const N: usize>(&self, address: u16) -> Option<[u8; N]> {
        self.memory.fixed_operands(address)
    }
    fn read_rom_be_u16(&mut self, start: RomAddress) -> Result<u16, u16> {
        self.memory.read_rom_be_u16(start)
    }
}

#[no_mangle]
#[inline(never)]
extern "C" fn native_enter() {
    unsafe {
        write_volatile(addr_of_mut!(NATIVE_STATE), 6);
    }
}

#[no_mangle]
#[inline(never)]
extern "C" fn native_publish() {
    unsafe {
        write_volatile(addr_of_mut!(NATIVE_STATE), 1);
    }
}

#[inline(never)]
#[no_mangle]
extern "C" fn native_pass_end() {
    unsafe {
        write_volatile(addr_of_mut!(NATIVE_STATE), 4);
    }
}

#[no_mangle]
#[inline(never)]
extern "C" fn engine_ready() {
    unsafe {
        write_volatile(addr_of_mut!(NATIVE_STATE), 5);
    }
}

#[gb_rt::entry]
fn main() -> ! {
    unsafe {
        // The reset mapping on MBC5 selects bank 1. Publish it to the
        // GBDK-compatible mapper shadow before running cartridge bytecode.
        write_volatile(0xff90 as *mut u8, 1);
        let vm = Vm::init_in(&mut *addr_of_mut!(VM), 0, NATIVE_PROGRAM.as_ptr() as u16);
        let native = NativeRuntime::init_in(&mut *addr_of_mut!(NATIVE), 0xff90);
        write_volatile(addr_of_mut!(NATIVE_ACTORS), vm.actors().as_ptr() as u16);
        write_volatile(
            addr_of_mut!(NATIVE_EVENT_SLOTS),
            vm.events() as *const _ as u16,
        );
        write_volatile(addr_of_mut!(NATIVE_UI), vm.ui() as *const _ as u16);
        vm.set_save_layout(rgb_vm::save::SaveLayout::new(*b"SAVE", 5325).unwrap());
        write_volatile(addr_of_mut!(NATIVE_SCENES), vm.scenes() as *const _ as u16);
        write_volatile(
            addr_of_mut!(NATIVE_ACTOR_HEADS),
            vm.actor_list_heads().as_ptr() as u16,
        );
        write_volatile(
            addr_of_mut!(NATIVE_PALETTES),
            vm.palettes() as *const _ as u16,
        );
        write_volatile(addr_of_mut!(NATIVE_LINK), vm.link() as *const _ as u16);
        write_volatile(
            addr_of_mut!(NATIVE_PROJECTILES),
            vm.projectiles() as *const _ as u16,
        );
        write_volatile(addr_of_mut!(NATIVE_CAMERA), vm.camera() as *const _ as u16);
        write_volatile(addr_of_mut!(NATIVE_DIALOG), vm.dialog() as *const _ as u16);
        write_volatile(addr_of_mut!(NATIVE_AUDIO), vm.audio() as *const _ as u16);
        write_volatile(
            addr_of_mut!(NATIVE_TRACKER),
            &vm.audio().tracker as *const _ as u16,
        );
        write_volatile(
            addr_of_mut!(NATIVE_CHANNELS),
            vm.audio().tracker.channel_address() as u16,
        );
        engine_ready();
        vm.dialog_mut().fonts = rgb_vm::graphics::Far {
            bank: 0,
            address: read_volatile(core::ptr::addr_of!(NATIVE_FONT_TABLE)),
        };
        let [tile, attr, w, color] = read_volatile(core::ptr::addr_of!(NATIVE_GFX));
        let gfx = vm.graphics_mut();
        gfx.tilemap = rgb_vm::graphics::Far {
            bank: 1,
            address: tile,
        };
        gfx.attributes = rgb_vm::graphics::Far {
            bank: 1,
            address: attr,
        };
        gfx.width = w as u8;
        gfx.overlay_attribute = 0x83;
        gfx.allocated_sprite_tiles = 16;
        let [address, w, h] = read_volatile(core::ptr::addr_of!(NATIVE_WORLD_MAP));
        vm.world_mut().collision = rgb_vm::motion::CollisionMap {
            bank: 0,
            address,
            width: w as u8,
            height: h as u8,
        };
        let seed = read_volatile(core::ptr::addr_of!(NATIVE_MUSIC));
        for &event in &seed[1..=usize::from(seed[0])] {
            vm.events_mut().queue_music(event);
        }
        let mut pass = 0;
        let banks = 2u16 << read_volatile(0x148 as *const u8);
        let mut rom = Rom {
            memory: Mbc5Rom::claim(0xff90, banks)
                .unwrap()
                .with_color_hardware(color != 0)
                .with_native_music_routines(),
            frame: 0,
            modal_pos: 0,
        };
        loop {
            let joy = read_volatile(core::ptr::addr_of!(NATIVE_INPUT));
            let result = native.trace_cartridge_pass(
                vm,
                &mut rom,
                joy,
                |state| {
                    write_volatile(
                        addr_of_mut!(NATIVE_RECORD),
                        [
                            state.pc(),
                            0,
                            state.pc(),
                            state.bank() as u16,
                            state.stack().as_ptr() as u16,
                            state.stack().len() as u16,
                            state.globals().as_ptr() as u16,
                            pass,
                            u16::from(state.lock_count()),
                            u16::from(state.context_id()),
                        ],
                    );
                    write_volatile(addr_of_mut!(NATIVE_RAM_BANK), state.ram_bank());
                    native_enter();
                },
                |step, state| {
                    write_volatile(
                        addr_of_mut!(NATIVE_RECORD),
                        [
                            step.pc,
                            step.opcode as u16,
                            state.pc(),
                            state.bank() as u16,
                            state.stack().as_ptr() as u16,
                            state.stack().len() as u16,
                            state.globals().as_ptr() as u16,
                            pass,
                            u16::from(state.lock_count()),
                            u16::from(state.context_id()),
                        ],
                    );
                    native_publish();
                },
            );
            let code = match result {
                Ok(Pass::Done) => 0,
                Ok(Pass::Idle) => 1,
                Ok(Pass::Busy) => 2,
                Ok(Pass::Exception {
                    code,
                    parameters,
                    len,
                }) => {
                    let [lo, hi] = parameters.to_le_bytes();
                    write_volatile(
                        addr_of_mut!(NATIVE_EXCEPTION),
                        [code, vm.exception_bank(), len, lo, hi],
                    );
                    3
                }
                _ => fail(),
            };
            write_volatile(addr_of_mut!(NATIVE_PASS), code);
            native_pass_end();
            if matches!(result, Ok(Pass::Idle | Pass::Busy)) {
                for _ in 0..read_volatile(core::ptr::addr_of!(NATIVE_AUDIO_TICKS)) {
                    if vm.update_audio(&mut rom).is_err() {
                        fail();
                    }
                }
            }
            match result {
                Ok(Pass::Done | Pass::Exception { .. }) => break,
                Ok(Pass::Idle) => {
                    rom.frame = rom.frame.wrapping_add(1);
                    pass += 1;
                }
                Ok(Pass::Busy) => pass += 1,
                _ => fail(),
            }
        }
        write_volatile(addr_of_mut!(NATIVE_STATE), 2);
    }
    loop {
        core::hint::spin_loop();
    }
}

fn fail() -> ! {
    unsafe {
        write_volatile(addr_of_mut!(NATIVE_STATE), 3);
    }
    loop {
        core::hint::spin_loop();
    }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    fail()
}
