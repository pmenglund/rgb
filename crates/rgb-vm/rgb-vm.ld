/* Bank 1 is the ordinary dispatch window. Banks 2 and 3 are available for
   game data and original cartridge routines. Each bank uses the CPU's
   4000-7fff window, and a distinct load address in the cartridge image. */
SECTIONS {
    OVERLAY 0x4000 : AT(0x4000) { .rgb_dispatch { *(.rgb.dispatch) } }
    OVERLAY 0x4000 : AT(0x28000) { .rgb_audio { *(.rgb.audio) } }
    OVERLAY 0x4000 : AT(0x24000) { .rgb_dialog { *(.rgb.dialog) } }
    OVERLAY 0x4000 : AT(0x20000) { .rgb_world { *(.rgb.world) } }
    OVERLAY 0x4000 : AT(0x1c000) { .rgb_peripherals { *(.rgb.peripherals) } }
    OVERLAY 0x4000 : AT(0x18000) { .rgb_video { *(.rgb.video) } }
    OVERLAY 0x4000 : AT(0x14000) { .rgb_motion { *(.rgb.motion) } }
    OVERLAY 0x4000 : AT(0x10000) { .rgb_engine { *(.rgb.math) *(.rgb.engine) } }
}
ASSERT(LOADADDR(.data) + SIZEOF(.data) <= 0x4000, "resident GBVM exceeds fixed ROM");
ASSERT(SIZEOF(.rgb_dispatch) <= 0x4000, "GBVM dispatch exceeds its bank");
ASSERT(SIZEOF(.rgb_engine) <= 0x4000, "GBVM engine exceeds its bank");
ASSERT(SIZEOF(.rgb_motion) <= 0x4000, "GBVM motion exceeds its bank");
ASSERT(SIZEOF(.rgb_video) <= 0x4000, "GBVM video exceeds its bank");
ASSERT(SIZEOF(.rgb_peripherals) <= 0x4000, "GBVM peripherals exceed their bank");
ASSERT(SIZEOF(.rgb_world) <= 0x4000, "GBVM world exceeds its bank");
ASSERT(SIZEOF(.rgb_dialog) <= 0x4000, "GBVM dialog exceeds its bank");
ASSERT(SIZEOF(.rgb_audio) <= 0x4000, "GBVM audio exceeds its bank");
