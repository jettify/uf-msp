#![no_std]
#![doc = include_str!("../README.md")]

mod codec;
/// MSP command IDs.
pub mod commands;
mod constants;
mod error;
pub mod packets;
mod parser;

pub use codec::MspDecode;
pub use codec::MspPayload;
pub use codec::write_packet_to_buffer;
pub use codec::write_raw_frame_to_buffer;
pub use codec::write_request_to_buffer;
pub use error::CapacityError;
pub use error::MspDecodeError;
pub use error::MspEncodeError;
pub use error::MspError;
pub use error::MspFrameError;
pub use error::Result;
pub use parser::MspDirection;
pub use parser::MspFrame;
pub use parser::MspParser;
pub use parser::MspVersion;
pub use parser::crc8_dvbs2_slice;

#[doc(hidden)]
pub mod __private {
    /// Rejects repeated `(command ID, direction)` pairs in `msp_packet_enum!`.
    pub const fn assert_unique_variants(mut variants: &[(u16, u8)]) {
        while let Some((&(command, direction), remaining)) = variants.split_first() {
            let mut others = remaining;
            while let Some((&(other_command, other_direction), rest)) = others.split_first() {
                assert!(
                    command != other_command || direction != other_direction,
                    "msp_packet_enum!: duplicate command and direction",
                );
                others = rest;
            }
            variants = remaining;
        }
    }
}
