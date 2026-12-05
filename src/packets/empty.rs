use crate::MspDecodeError;
use crate::MspDirection;
use crate::MspEncodeError;
use crate::MspPayload;

/// An empty request payload for MSP command `CMD`.
///
/// Decoding a nonempty payload returns [`MspDecodeError::InvalidPayload`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspRequest<const CMD: u16>;

impl<const CMD: u16> MspPayload for MspRequest<CMD> {
    const COMMAND_ID: u16 = CMD;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 0;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        decode_empty(CMD, data)?;
        Ok(Self)
    }

    fn to_bytes(&self, _buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        Ok(0)
    }
}

/// An empty acknowledgment payload for MSP command `CMD`.
///
/// Decoding a nonempty payload returns [`MspDecodeError::InvalidPayload`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspAck<const CMD: u16>;

impl<const CMD: u16> MspPayload for MspAck<CMD> {
    const COMMAND_ID: u16 = CMD;
    const DIRECTION: MspDirection = MspDirection::Response;
    const MIN_PAYLOAD_SIZE: usize = 0;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        decode_empty(CMD, data)?;
        Ok(Self)
    }

    fn to_bytes(&self, _buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        Ok(0)
    }
}

fn decode_empty(command_id: u16, data: &[u8]) -> Result<(), MspDecodeError> {
    if data.is_empty() {
        Ok(())
    } else {
        Err(MspDecodeError::InvalidPayload { command_id })
    }
}
