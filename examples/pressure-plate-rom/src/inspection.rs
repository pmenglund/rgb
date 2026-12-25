//! Inspection-only wire format. The author chooses the fields in inspect_fields.rs.
use crate::game::Room;
use core::{mem::size_of, ptr::addr_of_mut};

macro_rules! encode {
    (bool, $value:expr) => {
        [u8::from($value)]
    };
    (u8, $value:expr) => {
        [$value]
    };
    (u16, $value:expr) => {
        $value.to_le_bytes()
    };
    ($other:ident, $value:expr) => {
        compile_error!("inspection fields support bool, u8 and u16")
    };
}

macro_rules! inspect_fields {
    (|$room:ident| $( $name:ident : $ty:ident = $value:expr ),+ $(,)?) => {
        const SLOT_SIZE: usize = 2 $(+ size_of::<$ty>())+;
        const _: () = assert!(SLOT_SIZE <= 255);
        const SCHEMA: &str = concat!("game_update:u16\n", $(stringify!($name), ":", stringify!($ty), "\n",)+);

        // The host locates both symbols in the ELF and reads the schema from the ROM.
        #[used(linker)]
        #[no_mangle]
        static RGB_INSPECT_SCHEMA_V1: [u8; SCHEMA.len()] =
            *SCHEMA.as_bytes().first_chunk().unwrap();
        #[no_mangle]
        static mut RGB_INSPECT_V1: [u8; 1 + 2 * SLOT_SIZE] = [0; 1 + 2 * SLOT_SIZE];

        pub fn capture($room: &Room, update: u16) -> [u8; SLOT_SIZE] {
            let mut bytes = [0; SLOT_SIZE];
            bytes[..2].copy_from_slice(&update.to_le_bytes());
            let mut offset = 2;
            $(
                let value: $ty = $value;
                let field = encode!($ty, value);
                bytes[offset..offset + field.len()].copy_from_slice(&field);
                offset += field.len();
            )+
            debug_assert_eq!(offset, SLOT_SIZE);
            bytes
        }

        /// No completed picture is available while replacing the LCD map.
        #[allow(dead_code)]
        pub fn suspend() {
            // The same single writer that publishes slots owns the selector.
            unsafe {addr_of_mut!(RGB_INSPECT_V1).cast::<u8>().write_volatile(0);}
        }

        pub fn publish(bytes: [u8; SLOT_SIZE]) {
            let slot = bytes[0] & 1;
            let base = addr_of_mut!(RGB_INSPECT_V1).cast::<u8>();
            // One game loop owns both slots. Commit only after the inactive slot is complete.
            unsafe {
                base.add(1 + usize::from(slot) * SLOT_SIZE)
                    .cast::<[u8; SLOT_SIZE]>()
                    .write_volatile(bytes);
                base.write_volatile(0xa0 | slot);
            }
        }
    };
}

include!("inspect_fields.rs");
