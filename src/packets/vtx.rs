use crate::MspDecodeError;
use crate::MspDirection;
use crate::MspEncodeError;
use crate::MspPayload;
use crate::codec::PayloadReader;
use crate::codec::PayloadWriter;
use crate::commands::MSP_SET_VTX_CONFIG;
use crate::commands::MSP_VTX_CONFIG;

/// Dimensions of a VTX table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspVtxTableDimensions {
    pub bands: u8,
    pub channels: u8,
    pub power_levels: u8,
}

impl MspVtxTableDimensions {
    fn read(reader: &mut PayloadReader<'_>) -> Result<Self, MspDecodeError> {
        Ok(Self {
            bands: reader.read_u8()?,
            channels: reader.read_u8()?,
            power_levels: reader.read_u8()?,
        })
    }

    fn write(&self, writer: &mut PayloadWriter<'_>) -> Result<(), MspEncodeError> {
        writer.write_u8(self.bands)?;
        writer.write_u8(self.channels)?;
        writer.write_u8(self.power_levels)
    }
}

/// API 1.42 extension to the Betaflight VTX configuration reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspVtxConfigExtension {
    pub pit_mode_frequency_mhz: u16,
    pub table_available: bool,
    pub table: MspVtxTableDimensions,
}

/// Betaflight-format `MSP_VTX_CONFIG` reply.
///
/// For INAV, select [`MspInavVtxConfig`] based on the controller's firmware.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_VTX_CONFIG")]
pub struct MspVtxConfig {
    pub device_type: u8,
    pub band: u8,
    pub channel: u8,
    pub power: u8,
    pub pit_mode: u8,
    pub frequency_mhz: u16,
    pub device_ready: bool,
    pub low_power_disarm: u8,
    pub extension: Option<MspVtxConfigExtension>,
}

impl MspPayload for MspVtxConfig {
    const COMMAND_ID: u16 = MSP_VTX_CONFIG;
    const MIN_PAYLOAD_SIZE: usize = 9;

    fn payload_size(&self) -> usize {
        if self.extension.is_some() { 15 } else { 9 }
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        let mut config = Self {
            device_type: reader.read_u8()?,
            band: reader.read_u8()?,
            channel: reader.read_u8()?,
            power: reader.read_u8()?,
            pit_mode: reader.read_u8()?,
            frequency_mhz: reader.read_u16()?,
            device_ready: reader.read_bool()?,
            low_power_disarm: reader.read_u8()?,
            extension: None,
        };
        if reader.remaining_len() != 0 {
            config.extension = Some(MspVtxConfigExtension {
                pit_mode_frequency_mhz: reader.read_u16()?,
                table_available: reader.read_bool()?,
                table: MspVtxTableDimensions::read(&mut reader)?,
            });
        }
        Ok(config)
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_u8(self.device_type)?;
        writer.write_u8(self.band)?;
        writer.write_u8(self.channel)?;
        writer.write_u8(self.power)?;
        writer.write_u8(self.pit_mode)?;
        writer.write_u16(self.frequency_mhz)?;
        writer.write_bool(self.device_ready)?;
        writer.write_u8(self.low_power_disarm)?;
        if let Some(extension) = self.extension {
            writer.write_u16(extension.pit_mode_frequency_mhz)?;
            writer.write_bool(extension.table_available)?;
            extension.table.write(&mut writer)?;
        }
        Ok(writer.written())
    }
}

/// INAV-format `MSP_VTX_CONFIG` reply.
///
/// Select this type for INAV controllers. The configured form carries table
/// dimensions and a minimum power index, and omits the Betaflight frequency field.
///
/// The decoder accepts the single byte `0xff` for an absent device and exactly
/// 12 bytes for a configured device. It rejects legacy 7- and 11-byte INAV
/// replies and longer replies, including future extensions. This strict length
/// check also rejects the 15-byte Betaflight reply, which shares the command ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_VTX_CONFIG")]
pub enum MspInavVtxConfig {
    /// The one-byte `VTXDEV_UNKNOWN` reply.
    NoDevice,
    Configured(MspInavVtxDeviceConfig),
}

/// VTX settings and table capabilities reported by INAV for a configured device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspInavVtxDeviceConfig {
    pub device_type: u8,
    pub band: u8,
    pub channel: u8,
    pub power: u8,
    pub pit_mode: u8,
    pub device_ready: bool,
    pub low_power_disarm: u8,
    pub table_available: bool,
    pub table: MspVtxTableDimensions,
    pub min_power_index: u8,
}

impl MspInavVtxConfig {
    const UNKNOWN_DEVICE: u8 = 0xff;
    const CONFIGURED_SIZE: usize = 12;
}

impl MspPayload for MspInavVtxConfig {
    const COMMAND_ID: u16 = MSP_VTX_CONFIG;
    const MIN_PAYLOAD_SIZE: usize = 1;

    fn payload_size(&self) -> usize {
        match self {
            Self::NoDevice => Self::MIN_PAYLOAD_SIZE,
            Self::Configured(_) => Self::CONFIGURED_SIZE,
        }
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        if data == [Self::UNKNOWN_DEVICE] {
            return Ok(Self::NoDevice);
        }
        let required = if data.is_empty() {
            Self::MIN_PAYLOAD_SIZE
        } else {
            Self::CONFIGURED_SIZE
        };
        let mut reader = PayloadReader::with_min_size(Self::COMMAND_ID, data, required)?;
        if data.len() > Self::CONFIGURED_SIZE {
            return Err(MspDecodeError::InvalidPayload {
                command_id: Self::COMMAND_ID,
            });
        }
        Ok(Self::Configured(MspInavVtxDeviceConfig {
            device_type: reader.read_u8()?,
            band: reader.read_u8()?,
            channel: reader.read_u8()?,
            power: reader.read_u8()?,
            pit_mode: reader.read_u8()?,
            device_ready: reader.read_bool()?,
            low_power_disarm: reader.read_u8()?,
            table_available: reader.read_bool()?,
            table: MspVtxTableDimensions::read(&mut reader)?,
            min_power_index: reader.read_u8()?,
        }))
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        match self {
            Self::NoDevice => writer.write_u8(Self::UNKNOWN_DEVICE)?,
            Self::Configured(config) => {
                writer.write_u8(config.device_type)?;
                writer.write_u8(config.band)?;
                writer.write_u8(config.channel)?;
                writer.write_u8(config.power)?;
                writer.write_u8(config.pit_mode)?;
                writer.write_bool(config.device_ready)?;
                writer.write_u8(config.low_power_disarm)?;
                writer.write_bool(config.table_available)?;
                config.table.write(&mut writer)?;
                writer.write_u8(config.min_power_index)?;
            }
        }
        Ok(writer.written())
    }
}

/// `MSP_SET_VTX_CONFIG` request, including the short forms used by ExpressLRS Backpack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_SET_VTX_CONFIG")]
pub struct MspSetVtxConfig {
    /// Encoded band/channel index or a frequency in MHz, as interpreted by the receiver.
    pub frequency_or_channel: u16,
    /// Optional trailing fields for longer Betaflight / ExpressLRS payloads.
    pub tail: Option<MspSetVtxTail>,
}

impl MspSetVtxConfig {
    #[must_use]
    pub const fn power(&self) -> Option<u8> {
        match &self.tail {
            Some(tail) => Some(tail.power()),
            None => None,
        }
    }

    #[must_use]
    pub const fn pit_mode(&self) -> Option<u8> {
        match &self.tail {
            Some(tail) => Some(tail.pit_mode()),
            None => None,
        }
    }

    #[must_use]
    pub const fn low_power_disarm(&self) -> Option<u8> {
        match &self.tail {
            Some(tail) => tail.low_power_disarm(),
            None => None,
        }
    }

    #[must_use]
    pub const fn pit_mode_frequency_mhz(&self) -> Option<u16> {
        match &self.tail {
            Some(tail) => tail.pit_mode_frequency_mhz(),
            None => None,
        }
    }

    /// Returns `(band, channel, frequency_mhz)` if explicit tuning fields are present.
    #[must_use]
    pub const fn tuning(&self) -> Option<(u8, u8, u16)> {
        match &self.tail {
            Some(tail) => tail.tuning(),
            None => None,
        }
    }

    /// Returns `(dimensions, clear)` if VTX table setup fields are present.
    #[must_use]
    pub const fn table(&self) -> Option<(MspVtxTableDimensions, bool)> {
        match &self.tail {
            Some(tail) => tail.table(),
            None => None,
        }
    }
}

/// Cumulative trailing fields for [`MspSetVtxConfig`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum MspSetVtxTail {
    /// 4-byte payload: adds power level and pit mode.
    Power {
        power: u8,
        /// Raw pit-mode byte, including values passed through by ExpressLRS.
        pit_mode: u8,
    },
    /// 5-byte payload: adds low-power disarm mode.
    Disarm {
        power: u8,
        pit_mode: u8,
        low_power_disarm: u8,
    },
    /// 7-byte payload (API 1.42+): adds pit-mode frequency.
    PitModeFrequency {
        power: u8,
        pit_mode: u8,
        low_power_disarm: u8,
        pit_mode_frequency_mhz: u16,
    },
    /// 11-byte payload: adds explicit band, channel, and frequency.
    Tuning {
        power: u8,
        pit_mode: u8,
        low_power_disarm: u8,
        pit_mode_frequency_mhz: u16,
        band: u8,
        channel: u8,
        frequency_mhz: u16,
    },
    /// 15-byte payload: adds VTX table dimensions and clear flag.
    Table {
        power: u8,
        pit_mode: u8,
        low_power_disarm: u8,
        pit_mode_frequency_mhz: u16,
        band: u8,
        channel: u8,
        frequency_mhz: u16,
        dimensions: MspVtxTableDimensions,
        clear: bool,
    },
}

impl MspSetVtxTail {
    #[must_use]
    pub const fn encoded_size(&self) -> usize {
        match self {
            Self::Power { .. } => 2,
            Self::Disarm { .. } => 3,
            Self::PitModeFrequency { .. } => 5,
            Self::Tuning { .. } => 9,
            Self::Table { .. } => 13,
        }
    }

    #[must_use]
    pub const fn power(&self) -> u8 {
        match *self {
            Self::Power { power, .. }
            | Self::Disarm { power, .. }
            | Self::PitModeFrequency { power, .. }
            | Self::Tuning { power, .. }
            | Self::Table { power, .. } => power,
        }
    }

    #[must_use]
    pub const fn pit_mode(&self) -> u8 {
        match *self {
            Self::Power { pit_mode, .. }
            | Self::Disarm { pit_mode, .. }
            | Self::PitModeFrequency { pit_mode, .. }
            | Self::Tuning { pit_mode, .. }
            | Self::Table { pit_mode, .. } => pit_mode,
        }
    }

    #[must_use]
    pub const fn low_power_disarm(&self) -> Option<u8> {
        match *self {
            Self::Power { .. } => None,
            Self::Disarm {
                low_power_disarm, ..
            }
            | Self::PitModeFrequency {
                low_power_disarm, ..
            }
            | Self::Tuning {
                low_power_disarm, ..
            }
            | Self::Table {
                low_power_disarm, ..
            } => Some(low_power_disarm),
        }
    }

    #[must_use]
    pub const fn pit_mode_frequency_mhz(&self) -> Option<u16> {
        match *self {
            Self::Power { .. } | Self::Disarm { .. } => None,
            Self::PitModeFrequency {
                pit_mode_frequency_mhz,
                ..
            }
            | Self::Tuning {
                pit_mode_frequency_mhz,
                ..
            }
            | Self::Table {
                pit_mode_frequency_mhz,
                ..
            } => Some(pit_mode_frequency_mhz),
        }
    }

    #[must_use]
    pub const fn tuning(&self) -> Option<(u8, u8, u16)> {
        match *self {
            Self::Power { .. } | Self::Disarm { .. } | Self::PitModeFrequency { .. } => None,
            Self::Tuning {
                band,
                channel,
                frequency_mhz,
                ..
            }
            | Self::Table {
                band,
                channel,
                frequency_mhz,
                ..
            } => Some((band, channel, frequency_mhz)),
        }
    }

    #[must_use]
    pub const fn table(&self) -> Option<(MspVtxTableDimensions, bool)> {
        match *self {
            Self::Power { .. }
            | Self::Disarm { .. }
            | Self::PitModeFrequency { .. }
            | Self::Tuning { .. } => None,
            Self::Table {
                dimensions, clear, ..
            } => Some((dimensions, clear)),
        }
    }
}

impl MspPayload for MspSetVtxConfig {
    const COMMAND_ID: u16 = MSP_SET_VTX_CONFIG;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 2;

    fn payload_size(&self) -> usize {
        Self::MIN_PAYLOAD_SIZE.saturating_add(self.tail.map_or(0, |tail| tail.encoded_size()))
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        let frequency_or_channel = reader.read_u16()?;
        let tail = if reader.remaining_len() == 0 {
            None
        } else {
            let power = reader.read_u8()?;
            let pit_mode = reader.read_u8()?;
            if reader.remaining_len() == 0 {
                Some(MspSetVtxTail::Power { power, pit_mode })
            } else {
                let low_power_disarm = reader.read_u8()?;
                if reader.remaining_len() == 0 {
                    Some(MspSetVtxTail::Disarm {
                        power,
                        pit_mode,
                        low_power_disarm,
                    })
                } else {
                    let pit_mode_frequency_mhz = reader.read_u16()?;
                    if reader.remaining_len() == 0 {
                        Some(MspSetVtxTail::PitModeFrequency {
                            power,
                            pit_mode,
                            low_power_disarm,
                            pit_mode_frequency_mhz,
                        })
                    } else {
                        let band = reader.read_u8()?;
                        let channel = reader.read_u8()?;
                        let frequency_mhz = reader.read_u16()?;
                        if reader.remaining_len() == 0 {
                            Some(MspSetVtxTail::Tuning {
                                power,
                                pit_mode,
                                low_power_disarm,
                                pit_mode_frequency_mhz,
                                band,
                                channel,
                                frequency_mhz,
                            })
                        } else {
                            let dimensions = MspVtxTableDimensions::read(&mut reader)?;
                            let clear = reader.read_bool()?;
                            Some(MspSetVtxTail::Table {
                                power,
                                pit_mode,
                                low_power_disarm,
                                pit_mode_frequency_mhz,
                                band,
                                channel,
                                frequency_mhz,
                                dimensions,
                                clear,
                            })
                        }
                    }
                }
            }
        };
        Ok(Self {
            frequency_or_channel,
            tail,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_u16(self.frequency_or_channel)?;
        if let Some(tail) = self.tail {
            writer.write_u8(tail.power())?;
            writer.write_u8(tail.pit_mode())?;
            if let Some(low_power_disarm) = tail.low_power_disarm() {
                writer.write_u8(low_power_disarm)?;
            }
            if let Some(pit_mode_frequency_mhz) = tail.pit_mode_frequency_mhz() {
                writer.write_u16(pit_mode_frequency_mhz)?;
            }
            if let Some((band, channel, frequency_mhz)) = tail.tuning() {
                writer.write_u8(band)?;
                writer.write_u8(channel)?;
                writer.write_u16(frequency_mhz)?;
            }
            if let Some((dimensions, clear)) = tail.table() {
                dimensions.write(&mut writer)?;
                writer.write_bool(clear)?;
            }
        }
        Ok(writer.written())
    }
}
