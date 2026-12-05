use core::mem::size_of_val;

use heapless::Vec;

use crate::CapacityError;
use crate::MspDecodeError;
use crate::MspDirection;
use crate::MspEncodeError;
use crate::MspFrame;
use crate::MspPayload;
use crate::codec::PayloadReader;
use crate::codec::PayloadWriter;
use crate::commands::MSP_OSD_CONFIG;
use crate::commands::MSP_SET_OSD_CONFIG;

/// Storage for current Betaflight OSD elements with room for additional elements.
pub const MAX_OSD_ITEMS: usize = 128;
/// Betaflight stores statistics in a 32-bit mask.
pub const MAX_OSD_STATS: usize = 32;
/// Number of OSD timers defined by Betaflight.
pub const MAX_OSD_TIMERS: usize = 2;

const GENERAL_ADDRESS: u8 = 0xff;
const TIMER_ADDRESS: u8 = 0xfe;
const GENERAL_SIZE: usize = 10;
const EXTENDED_SIZE: usize = 8;

/// OSD settings returned by `MSP_OSD_CONFIG`.
///
/// Read replies with [`crate::MspParser::next`] and decode them with
/// [`MspOsdConfig::try_from`]. This keeps the OSD storage out of [`crate::MspPacket`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspOsdConfig {
    pub flags: u8,
    pub video_system: u8,
    pub units: u8,
    pub rssi_alarm: u8,
    pub capacity_alarm: u16,
    pub altitude_alarm: u16,
    item_positions: Vec<u16, MAX_OSD_ITEMS, u8>,
    statistics: Vec<u8, MAX_OSD_STATS, u8>,
    timers: Vec<u16, MAX_OSD_TIMERS, u8>,
    pub enabled_warnings_low: u16,
    pub extended: Option<MspOsdConfigExtended>,
}

impl MspOsdConfig {
    /// Returns packed positions and visibility flags in OSD item order.
    #[must_use]
    pub fn item_positions(&self) -> &[u16] {
        self.item_positions.as_slice()
    }

    /// Replaces the packed item positions.
    ///
    /// # Errors
    ///
    /// Returns a capacity error if the slice exceeds `MAX_OSD_ITEMS`.
    pub fn set_item_positions(&mut self, positions: &[u16]) -> Result<(), CapacityError> {
        self.item_positions = copy_values(positions)?;
        Ok(())
    }

    /// Returns post-flight statistic states in OSD statistic order.
    #[must_use]
    pub fn statistics(&self) -> &[u8] {
        self.statistics.as_slice()
    }

    /// Replaces the post-flight statistic states.
    ///
    /// # Errors
    ///
    /// Returns a capacity error if the slice exceeds `MAX_OSD_STATS`.
    pub fn set_statistics(&mut self, statistics: &[u8]) -> Result<(), CapacityError> {
        self.statistics = copy_values(statistics)?;
        Ok(())
    }

    /// Returns packed timer values in OSD timer order.
    #[must_use]
    pub fn timers(&self) -> &[u16] {
        self.timers.as_slice()
    }

    /// Replaces the packed timer values.
    ///
    /// # Errors
    ///
    /// Returns a capacity error if the slice exceeds `MAX_OSD_TIMERS`.
    pub fn set_timers(&mut self, timers: &[u16]) -> Result<(), CapacityError> {
        self.timers = copy_values(timers)?;
        Ok(())
    }
}

/// Fields appended to the OSD response since Betaflight MSP API 1.41.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspOsdConfigExtended {
    pub warning_count: u8,
    pub enabled_warnings: u32,
    pub profile_count: u8,
    pub profile_index: u8,
    pub stick_overlay_mode: u8,
    /// Camera frame width and height (API 1.43).
    pub camera_frame: Option<[u8; 2]>,
    /// Requires the camera frame fields (API 1.46).
    pub link_quality_alarm: Option<u16>,
    /// Requires the link quality alarm field (API 1.47).
    pub rssi_dbm_alarm: Option<i16>,
}

fn copy_values<T: Copy, const N: usize>(values: &[T]) -> Result<Vec<T, N, u8>, CapacityError> {
    Vec::from_slice(values).map_err(|_capacity_error| CapacityError::new(N, values.len()))
}

fn read_words<const N: usize>(
    reader: &mut PayloadReader<'_>,
    count: usize,
) -> Result<Vec<u16, N, u8>, MspDecodeError> {
    let capacity_error = MspDecodeError::CapacityExceeded {
        command_id: MSP_OSD_CONFIG,
        capacity: N,
        requested: count,
    };
    if count > N {
        return Err(capacity_error);
    }
    let mut words = Vec::new();
    for _ in 0..count {
        words
            .push(reader.read_u16()?)
            .map_err(|_word| capacity_error)?;
    }
    Ok(words)
}

fn write_count(writer: &mut PayloadWriter<'_>, count: usize) -> Result<(), MspEncodeError> {
    writer.write_u8(u8::try_from(count).map_err(|_length_conversion_error| {
        MspEncodeError::PayloadTooLarge {
            max: usize::from(u8::MAX),
            actual: count,
        }
    })?)
}

impl MspPayload for MspOsdConfig {
    const COMMAND_ID: u16 = MSP_OSD_CONFIG;
    const MIN_PAYLOAD_SIZE: usize = 14;

    fn payload_size(&self) -> usize {
        let extended_size = self.extended.map_or(0, |ext| {
            [
                EXTENDED_SIZE,
                ext.camera_frame.map_or(0, |_| 2),
                ext.link_quality_alarm.map_or(0, |_| 2),
                ext.rssi_dbm_alarm.map_or(0, |_| 2),
            ]
            .into_iter()
            .sum()
        });
        Self::MIN_PAYLOAD_SIZE
            .saturating_add(size_of_val(self.item_positions()))
            .saturating_add(self.statistics().len())
            .saturating_add(size_of_val(self.timers()))
            .saturating_add(extended_size)
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        let flags = reader.read_u8()?;
        let video_system = reader.read_u8()?;
        let units = reader.read_u8()?;
        let rssi_alarm = reader.read_u8()?;
        let capacity_alarm = reader.read_u16()?;
        reader.read_u8()?; // Reserved byte from the old fly-time alarm.
        let item_count = usize::from(reader.read_u8()?);
        let altitude_alarm = reader.read_u16()?;
        let item_positions = read_words(&mut reader, item_count)?;
        let stat_count = usize::from(reader.read_u8()?);
        let statistics = reader.read_vec(stat_count)?;
        let timer_count = usize::from(reader.read_u8()?);
        let timers = read_words(&mut reader, timer_count)?;
        let enabled_warnings_low = reader.read_u16()?;

        let extended = if reader.remaining_len() == 0 {
            None
        } else {
            Some(MspOsdConfigExtended {
                warning_count: reader.read_u8()?,
                enabled_warnings: reader.read_u32()?,
                profile_count: reader.read_u8()?,
                profile_index: reader.read_u8()?,
                stick_overlay_mode: reader.read_u8()?,
                camera_frame: (reader.remaining_len() != 0)
                    .then(|| reader.read_array())
                    .transpose()?,
                link_quality_alarm: (reader.remaining_len() != 0)
                    .then(|| reader.read_u16())
                    .transpose()?,
                rssi_dbm_alarm: (reader.remaining_len() != 0)
                    .then(|| reader.read_i16())
                    .transpose()?,
            })
        };

        Ok(Self {
            flags,
            video_system,
            units,
            rssi_alarm,
            capacity_alarm,
            altitude_alarm,
            item_positions,
            statistics,
            timers,
            enabled_warnings_low,
            extended,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        if let Some(ext) = self.extended
            && ((ext.link_quality_alarm.is_some() && ext.camera_frame.is_none())
                || (ext.rssi_dbm_alarm.is_some() && ext.link_quality_alarm.is_none()))
        {
            return Err(MspEncodeError::InvalidPayload {
                command_id: Self::COMMAND_ID,
            });
        }

        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_u8(self.flags)?;
        writer.write_u8(self.video_system)?;
        writer.write_u8(self.units)?;
        writer.write_u8(self.rssi_alarm)?;
        writer.write_u16(self.capacity_alarm)?;
        writer.write_u8(0)?;
        write_count(&mut writer, self.item_positions().len())?;
        writer.write_u16(self.altitude_alarm)?;
        for &position in self.item_positions() {
            writer.write_u16(position)?;
        }
        writer.write_len_prefixed_bytes(self.statistics())?;
        write_count(&mut writer, self.timers().len())?;
        for &timer in self.timers() {
            writer.write_u16(timer)?;
        }
        writer.write_u16(self.enabled_warnings_low)?;
        if let Some(ext) = self.extended {
            writer.write_u8(ext.warning_count)?;
            writer.write_u32(ext.enabled_warnings)?;
            writer.write_u8(ext.profile_count)?;
            writer.write_u8(ext.profile_index)?;
            writer.write_u8(ext.stick_overlay_mode)?;
            if let Some(frame) = ext.camera_frame {
                writer.write_bytes(&frame)?;
            }
            if let Some(alarm) = ext.link_quality_alarm {
                writer.write_u16(alarm)?;
            }
            if let Some(alarm) = ext.rssi_dbm_alarm {
                writer.write_i16(alarm)?;
            }
        }
        Ok(writer.written())
    }
}

impl TryFrom<MspFrame<'_>> for MspOsdConfig {
    type Error = MspDecodeError;

    /// Decodes the settings from a validated OSD reply frame.
    ///
    /// # Errors
    ///
    /// Returns `UnsupportedCommand` for a different command or an OSD request,
    /// `RemoteError` for an OSD error reply, or a payload error for malformed settings.
    fn try_from(frame: MspFrame<'_>) -> Result<Self, Self::Error> {
        let command_id = frame.command_id();
        match frame.direction() {
            MspDirection::Response if command_id == Self::COMMAND_ID => {
                Self::from_bytes(frame.payload())
            }
            MspDirection::Error if command_id == Self::COMMAND_ID => {
                Err(MspDecodeError::RemoteError { command_id })
            }
            _ => Err(MspDecodeError::UnsupportedCommand { command_id }),
        }
    }
}

/// A setter request for `MSP_SET_OSD_CONFIG`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum MspSetOsdConfig {
    General(MspSetOsdGeneralConfig),
    Timer {
        index: u8,
        /// Packed timer source, precision, and alarm.
        value: u16,
    },
    Item {
        index: u8,
        /// Packed position and visibility, or a statistic state (zero or nonzero).
        value: u16,
        /// Zero selects post-flight statistics. An omitted screen defaults to 1.
        screen: Option<u8>,
    },
}

/// General OSD settings for the `0xff` setter address.
///
/// Betaflight uses the remaining payload length to decide which optional fields
/// to read. Use the 16-bit warning field before the 32-bit field. Fields after
/// the profile index form a contiguous suffix. A profile index can also be
/// sent alone, without either warning field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspSetOsdGeneralConfig {
    pub video_system: u8,
    pub units: u8,
    pub rssi_alarm: u8,
    pub capacity_alarm: u16,
    pub altitude_alarm: u16,
    pub enabled_warnings_low: Option<u16>,
    pub enabled_warnings: Option<u32>,
    pub profile_index: Option<u8>,
    pub stick_overlay_mode: Option<u8>,
    /// Camera frame width and height.
    pub camera_frame: Option<[u8; 2]>,
    pub link_quality_alarm: Option<u16>,
    pub rssi_dbm_alarm: Option<i16>,
}

impl MspSetOsdGeneralConfig {
    fn from_reader(reader: &mut PayloadReader<'_>) -> Result<Self, MspDecodeError> {
        let video_system = reader.read_u8()?;
        let units = reader.read_u8()?;
        let rssi_alarm = reader.read_u8()?;
        let capacity_alarm = reader.read_u16()?;
        reader.read_u16()?; // Unused fly-time alarm.
        Ok(Self {
            video_system,
            units,
            rssi_alarm,
            capacity_alarm,
            altitude_alarm: reader.read_u16()?,
            enabled_warnings_low: (reader.remaining_len() >= 2)
                .then(|| reader.read_u16())
                .transpose()?,
            enabled_warnings: (reader.remaining_len() >= 4)
                .then(|| reader.read_u32())
                .transpose()?,
            profile_index: (reader.remaining_len() >= 1)
                .then(|| reader.read_u8())
                .transpose()?,
            stick_overlay_mode: (reader.remaining_len() >= 1)
                .then(|| reader.read_u8())
                .transpose()?,
            camera_frame: (reader.remaining_len() >= 2)
                .then(|| reader.read_array())
                .transpose()?,
            link_quality_alarm: (reader.remaining_len() >= 2)
                .then(|| reader.read_u16())
                .transpose()?,
            rssi_dbm_alarm: (reader.remaining_len() >= 2)
                .then(|| reader.read_i16())
                .transpose()?,
        })
    }

    fn payload_size(&self) -> usize {
        [
            GENERAL_SIZE,
            self.enabled_warnings_low.map_or(0, |_| 2),
            self.enabled_warnings.map_or(0, |_| 4),
            usize::from(self.profile_index.is_some()),
            usize::from(self.stick_overlay_mode.is_some()),
            self.camera_frame.map_or(0, |_| 2),
            self.link_quality_alarm.map_or(0, |_| 2),
            self.rssi_dbm_alarm.map_or(0, |_| 2),
        ]
        .into_iter()
        .sum()
    }

    fn validate(&self) -> Result<(), MspEncodeError> {
        // Betaflight decodes optional trailing fields using `remaining_len() >= N` checks, so:
        // - `profile_index` + `stick_overlay_mode` (2 bytes) without `enabled_warnings_low`
        //   would be misread as `enabled_warnings_low`;
        // - `profile_index` + `stick_overlay_mode` + `camera_frame` (4 bytes) without
        //   `enabled_warnings` would be misread as `enabled_warnings`.
        if (self.enabled_warnings.is_some() && self.enabled_warnings_low.is_none())
            || (self.stick_overlay_mode.is_some()
                && (self.profile_index.is_none() || self.enabled_warnings_low.is_none()))
            || (self.camera_frame.is_some()
                && (self.stick_overlay_mode.is_none() || self.enabled_warnings.is_none()))
            || (self.link_quality_alarm.is_some() && self.camera_frame.is_none())
            || (self.rssi_dbm_alarm.is_some() && self.link_quality_alarm.is_none())
        {
            return Err(MspEncodeError::InvalidPayload {
                command_id: MSP_SET_OSD_CONFIG,
            });
        }
        Ok(())
    }

    fn write_to(&self, writer: &mut PayloadWriter<'_>) -> Result<(), MspEncodeError> {
        writer.write_u8(GENERAL_ADDRESS)?;
        writer.write_u8(self.video_system)?;
        writer.write_u8(self.units)?;
        writer.write_u8(self.rssi_alarm)?;
        writer.write_u16(self.capacity_alarm)?;
        writer.write_u16(0)?;
        writer.write_u16(self.altitude_alarm)?;
        if let Some(warnings) = self.enabled_warnings_low {
            writer.write_u16(warnings)?;
        }
        if let Some(warnings) = self.enabled_warnings {
            writer.write_u32(warnings)?;
        }
        if let Some(profile) = self.profile_index {
            writer.write_u8(profile)?;
        }
        if let Some(mode) = self.stick_overlay_mode {
            writer.write_u8(mode)?;
        }
        if let Some(frame) = self.camera_frame {
            writer.write_bytes(&frame)?;
        }
        if let Some(alarm) = self.link_quality_alarm {
            writer.write_u16(alarm)?;
        }
        if let Some(alarm) = self.rssi_dbm_alarm {
            writer.write_i16(alarm)?;
        }
        Ok(())
    }
}

impl MspPayload for MspSetOsdConfig {
    const COMMAND_ID: u16 = MSP_SET_OSD_CONFIG;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 3;

    fn payload_size(&self) -> usize {
        match self {
            Self::General(config) => config.payload_size(),
            Self::Timer { .. } => 4,
            Self::Item { screen, .. } => {
                if screen.is_some() {
                    4
                } else {
                    3
                }
            }
        }
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        match reader.read_u8()? {
            GENERAL_ADDRESS => MspSetOsdGeneralConfig::from_reader(&mut reader).map(Self::General),
            TIMER_ADDRESS => Ok(Self::Timer {
                index: reader.read_u8()?,
                value: reader.read_u16()?,
            }),
            index => Ok(Self::Item {
                index,
                value: reader.read_u16()?,
                screen: (reader.remaining_len() != 0)
                    .then(|| reader.read_u8())
                    .transpose()?,
            }),
        }
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        match self {
            Self::General(config) => config.validate()?,
            Self::Timer { .. } => {}
            Self::Item { index, .. } => {
                if matches!(*index, GENERAL_ADDRESS | TIMER_ADDRESS) {
                    return Err(MspEncodeError::InvalidPayload {
                        command_id: Self::COMMAND_ID,
                    });
                }
            }
        }
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        match self {
            Self::General(config) => config.write_to(&mut writer)?,
            Self::Timer { index, value } => {
                writer.write_u8(TIMER_ADDRESS)?;
                writer.write_u8(*index)?;
                writer.write_u16(*value)?;
            }
            Self::Item {
                index,
                value,
                screen,
            } => {
                writer.write_u8(*index)?;
                writer.write_u16(*value)?;
                if let Some(screen) = screen {
                    writer.write_u8(*screen)?;
                }
            }
        }
        Ok(writer.written())
    }
}
