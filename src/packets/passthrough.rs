use crate::MspDecodeError;
use crate::MspDirection;
use crate::MspEncodeError;
use crate::MspPayload;
use crate::codec::PayloadReader;
use crate::codec::PayloadWriter;
use crate::commands::MSP_SET_PASSTHROUGH;

/// Request payload for `MSP_SET_PASSTHROUGH` (`0xF5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_SET_PASSTHROUGH")]
pub enum MspSetPassthroughRequest {
    /// Select BLHeli 4-way ESC passthrough using the legacy empty payload.
    EscFourWay,
    /// Select a passthrough mode explicitly.
    Mode {
        /// Firmware-defined mode ID, such as `0xFF` for BLHeli 4-way.
        mode: u8,
        /// Mode-specific argument, such as a serial port ID for mode `0xFD`.
        argument: u8,
    },
}

impl MspPayload for MspSetPassthroughRequest {
    const COMMAND_ID: u16 = MSP_SET_PASSTHROUGH;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 0;

    fn payload_size(&self) -> usize {
        match self {
            Self::EscFourWay => 0,
            Self::Mode { .. } => 2,
        }
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        match *data {
            [] => Ok(Self::EscFourWay),
            [mode, argument, ..] => Ok(Self::Mode { mode, argument }),
            [_] => Err(MspDecodeError::PayloadTooShort {
                command_id: Self::COMMAND_ID,
                required: 2,
                actual: 1,
            }),
        }
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        if let Self::Mode { mode, argument } = *self {
            writer.write_u8(mode)?;
            writer.write_u8(argument)?;
        }
        Ok(writer.written())
    }
}

/// Response payload for `MSP_SET_PASSTHROUGH` (`0xF5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_SET_PASSTHROUGH")]
pub struct MspSetPassthroughResponse {
    /// Number of available outputs for BLHeli 4-way. Other modes may use it as a success flag.
    pub value: u8,
}

impl MspPayload for MspSetPassthroughResponse {
    const COMMAND_ID: u16 = MSP_SET_PASSTHROUGH;
    const MIN_PAYLOAD_SIZE: usize = 1;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            value: reader.read_u8()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_u8(self.value)?;
        Ok(writer.written())
    }
}
