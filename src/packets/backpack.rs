use core::mem::size_of_val;

use crate::CapacityError;
use crate::MspDecodeError;
use crate::MspDirection;
use crate::MspEncodeError;
use crate::MspPayload;
use crate::codec::PayloadReader;
use crate::codec::PayloadWriter;
use crate::commands::MSP_ELRS_BACKPACK_SET_HEAD_TRACKING;
use crate::commands::MSP_ELRS_BACKPACK_SET_PTR;
use crate::commands::MSP_ELRS_BACKPACK_SET_RECORDING_STATE;

use super::rc::copy_channels;
use super::rc::decode_channels;
use super::rc::encode_channels;

/// Starts or stops DVR recording on an ExpressLRS Backpack device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_ELRS_BACKPACK_SET_RECORDING_STATE")]
pub struct MspBackpackSetRecordingState {
    pub recording: bool,
    pub delay_seconds: u16,
}

impl MspPayload for MspBackpackSetRecordingState {
    const COMMAND_ID: u16 = MSP_ELRS_BACKPACK_SET_RECORDING_STATE;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 3;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            recording: reader.read_bool()?,
            delay_seconds: reader.read_u16()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, Self::MIN_PAYLOAD_SIZE)?;
        writer.write_bool(self.recording)?;
        writer.write_u16(self.delay_seconds)?;
        Ok(writer.written())
    }
}

/// Enables or disables head-tracking forwarding on an ExpressLRS Backpack device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_ELRS_BACKPACK_SET_HEAD_TRACKING")]
pub struct MspBackpackSetHeadTracking {
    pub enabled: bool,
}

impl MspPayload for MspBackpackSetHeadTracking {
    const COMMAND_ID: u16 = MSP_ELRS_BACKPACK_SET_HEAD_TRACKING;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 1;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            enabled: reader.read_bool()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, Self::MIN_PAYLOAD_SIZE)?;
        writer.write_bool(self.enabled)?;
        Ok(writer.written())
    }
}

/// Maximum number of CRSF channels in an ExpressLRS Backpack head-tracking packet.
pub const MAX_BACKPACK_HEAD_TRACKING_CHANNELS: usize = 16;

type HeadTrackingChannels = heapless::Vec<u16, MAX_BACKPACK_HEAD_TRACKING_CHANNELS, u8>;

/// ExpressLRS Backpack head-tracking or trainer channel update.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_ELRS_BACKPACK_SET_PTR")]
pub struct MspBackpackSetPtr {
    channels: HeadTrackingChannels,
}

impl MspBackpackSetPtr {
    /// Copies CRSF channel values in wire order. Use `0xFFFF` to leave a channel unchanged.
    ///
    /// # Errors
    ///
    /// Returns a capacity error if the input exceeds the maximum channel count.
    pub fn new(channels: &[u16]) -> Result<Self, CapacityError> {
        copy_channels(channels).map(|channels| Self { channels })
    }

    /// Returns CRSF channel values in wire order.
    #[must_use]
    pub fn channels(&self) -> &[u16] {
        self.channels.as_slice()
    }
}

impl MspPayload for MspBackpackSetPtr {
    const COMMAND_ID: u16 = MSP_ELRS_BACKPACK_SET_PTR;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 0;

    fn payload_size(&self) -> usize {
        size_of_val(self.channels())
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        Ok(Self {
            channels: decode_channels(Self::COMMAND_ID, data)?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        encode_channels(self.channels(), buffer)
    }
}
