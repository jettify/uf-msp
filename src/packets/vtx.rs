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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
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

/// `MSP_SET_VTX_CONFIG` request, including the short forms used by ExpressLRS Backpack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspSetVtxConfig {
    /// Encoded band/channel index or a frequency in MHz, as interpreted by the receiver.
    pub frequency_or_channel: u16,
    /// Omit to send just the two-byte channel or frequency.
    pub power: Option<MspSetVtxPower>,
}

/// Optional power and pit-mode fields of `MSP_SET_VTX_CONFIG`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspSetVtxPower {
    pub power: u8,
    /// Raw pit-mode byte, including values passed through by ExpressLRS.
    pub pit_mode: u8,
    pub disarm: Option<MspSetVtxDisarm>,
}

/// Optional low-power disarm mode and API 1.42 fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspSetVtxDisarm {
    pub low_power_disarm: u8,
    pub pit_mode_frequency: Option<MspSetVtxPitMode>,
}

/// Optional pit-mode frequency and explicit tuning fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspSetVtxPitMode {
    pub frequency_mhz: u16,
    pub tuning: Option<MspSetVtxTuning>,
}

/// Explicit tuning fields and optional table setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspSetVtxTuning {
    pub band: u8,
    pub channel: u8,
    pub frequency_mhz: u16,
    pub table: Option<MspSetVtxTable>,
}

/// VTX table setup fields in `MSP_SET_VTX_CONFIG`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspSetVtxTable {
    pub dimensions: MspVtxTableDimensions,
    pub clear: bool,
}

impl MspPayload for MspSetVtxConfig {
    const COMMAND_ID: u16 = MSP_SET_VTX_CONFIG;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 2;

    fn payload_size(&self) -> usize {
        let Some(power) = self.power else { return 2 };
        let Some(disarm) = power.disarm else { return 4 };
        let Some(pit_mode) = disarm.pit_mode_frequency else {
            return 5;
        };
        let Some(tuning) = pit_mode.tuning else {
            return 7;
        };
        if tuning.table.is_some() { 15 } else { 11 }
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        let frequency_or_channel = reader.read_u16()?;
        let mut config = Self {
            frequency_or_channel,
            power: None,
        };
        if reader.remaining_len() == 0 {
            return Ok(config);
        }
        let power = config.power.insert(MspSetVtxPower {
            power: reader.read_u8()?,
            pit_mode: reader.read_u8()?,
            disarm: None,
        });
        if reader.remaining_len() == 0 {
            return Ok(config);
        }
        let disarm = power.disarm.insert(MspSetVtxDisarm {
            low_power_disarm: reader.read_u8()?,
            pit_mode_frequency: None,
        });
        if reader.remaining_len() == 0 {
            return Ok(config);
        }
        let pit_mode = disarm.pit_mode_frequency.insert(MspSetVtxPitMode {
            frequency_mhz: reader.read_u16()?,
            tuning: None,
        });
        if reader.remaining_len() == 0 {
            return Ok(config);
        }
        let tuning = pit_mode.tuning.insert(MspSetVtxTuning {
            band: reader.read_u8()?,
            channel: reader.read_u8()?,
            frequency_mhz: reader.read_u16()?,
            table: None,
        });
        if reader.remaining_len() != 0 {
            tuning.table = Some(MspSetVtxTable {
                dimensions: MspVtxTableDimensions::read(&mut reader)?,
                clear: reader.read_bool()?,
            });
        }
        Ok(config)
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_u16(self.frequency_or_channel)?;
        let Some(power) = self.power else {
            return Ok(writer.written());
        };
        writer.write_u8(power.power)?;
        writer.write_u8(power.pit_mode)?;
        let Some(disarm) = power.disarm else {
            return Ok(writer.written());
        };
        writer.write_u8(disarm.low_power_disarm)?;
        let Some(pit_mode) = disarm.pit_mode_frequency else {
            return Ok(writer.written());
        };
        writer.write_u16(pit_mode.frequency_mhz)?;
        let Some(tuning) = pit_mode.tuning else {
            return Ok(writer.written());
        };
        writer.write_u8(tuning.band)?;
        writer.write_u8(tuning.channel)?;
        writer.write_u16(tuning.frequency_mhz)?;
        if let Some(table) = tuning.table {
            table.dimensions.write(&mut writer)?;
            writer.write_bool(table.clear)?;
        }
        Ok(writer.written())
    }
}
