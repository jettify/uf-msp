use core::mem::size_of_val;

use heapless::Vec;

use crate::CapacityError;
use crate::MspDecodeError;
use crate::MspDirection;
use crate::MspEncodeError;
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
/// Decode a frame with [`MspDecode::decode_frame`](crate::MspDecode::decode_frame)
/// or select replies from a stream with [`crate::MspParser::decode_matching`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_OSD_CONFIG")]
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

/// Cumulative trailing fields appended to [`MspOsdConfigExtended`] in Betaflight API 1.43–1.47.
///
/// Using an enum makes out-of-order alarm combinations unrepresentable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum MspOsdConfigTail {
    /// API 1.43+: camera frame width and height.
    CameraFrame { camera_frame: [u8; 2] },
    /// API 1.46+: adds link quality alarm.
    LinkQualityAlarm {
        camera_frame: [u8; 2],
        link_quality_alarm: u16,
    },
    /// API 1.47+: adds RSSI dBm alarm.
    RssiDbmAlarm {
        camera_frame: [u8; 2],
        link_quality_alarm: u16,
        rssi_dbm_alarm: i16,
    },
}

impl MspOsdConfigTail {
    #[must_use]
    pub const fn encoded_size(&self) -> usize {
        match self {
            Self::CameraFrame { .. } => 2,
            Self::LinkQualityAlarm { .. } => 4,
            Self::RssiDbmAlarm { .. } => 6,
        }
    }

    #[must_use]
    pub const fn camera_frame(&self) -> [u8; 2] {
        match *self {
            Self::CameraFrame { camera_frame }
            | Self::LinkQualityAlarm { camera_frame, .. }
            | Self::RssiDbmAlarm { camera_frame, .. } => camera_frame,
        }
    }

    #[must_use]
    pub const fn link_quality_alarm(&self) -> Option<u16> {
        match *self {
            Self::CameraFrame { .. } => None,
            Self::LinkQualityAlarm {
                link_quality_alarm, ..
            }
            | Self::RssiDbmAlarm {
                link_quality_alarm, ..
            } => Some(link_quality_alarm),
        }
    }

    #[must_use]
    pub const fn rssi_dbm_alarm(&self) -> Option<i16> {
        match *self {
            Self::CameraFrame { .. } | Self::LinkQualityAlarm { .. } => None,
            Self::RssiDbmAlarm { rssi_dbm_alarm, .. } => Some(rssi_dbm_alarm),
        }
    }

    fn from_reader_strict(reader: &mut PayloadReader<'_>) -> Result<Option<Self>, MspDecodeError> {
        if reader.remaining_len() == 0 {
            return Ok(None);
        }
        let camera_frame = reader.read_array()?;
        if reader.remaining_len() == 0 {
            return Ok(Some(Self::CameraFrame { camera_frame }));
        }
        let link_quality_alarm = reader.read_u16()?;
        if reader.remaining_len() == 0 {
            return Ok(Some(Self::LinkQualityAlarm {
                camera_frame,
                link_quality_alarm,
            }));
        }
        Ok(Some(Self::RssiDbmAlarm {
            camera_frame,
            link_quality_alarm,
            rssi_dbm_alarm: reader.read_i16()?,
        }))
    }

    fn from_reader_lenient(reader: &mut PayloadReader<'_>) -> Result<Option<Self>, MspDecodeError> {
        if reader.remaining_len() < 2 {
            return Ok(None);
        }
        let camera_frame = reader.read_array()?;
        if reader.remaining_len() < 2 {
            return Ok(Some(Self::CameraFrame { camera_frame }));
        }
        let link_quality_alarm = reader.read_u16()?;
        if reader.remaining_len() < 2 {
            return Ok(Some(Self::LinkQualityAlarm {
                camera_frame,
                link_quality_alarm,
            }));
        }
        Ok(Some(Self::RssiDbmAlarm {
            camera_frame,
            link_quality_alarm,
            rssi_dbm_alarm: reader.read_i16()?,
        }))
    }

    fn write_to(&self, writer: &mut PayloadWriter<'_>) -> Result<(), MspEncodeError> {
        match *self {
            Self::CameraFrame { camera_frame } => writer.write_bytes(&camera_frame),
            Self::LinkQualityAlarm {
                camera_frame,
                link_quality_alarm,
            } => {
                writer.write_bytes(&camera_frame)?;
                writer.write_u16(link_quality_alarm)
            }
            Self::RssiDbmAlarm {
                camera_frame,
                link_quality_alarm,
                rssi_dbm_alarm,
            } => {
                writer.write_bytes(&camera_frame)?;
                writer.write_u16(link_quality_alarm)?;
                writer.write_i16(rssi_dbm_alarm)
            }
        }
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
    /// Optional trailing camera frame and RF alarm fields (API 1.43–1.47).
    pub tail: Option<MspOsdConfigTail>,
}

impl MspOsdConfigExtended {
    #[must_use]
    pub const fn camera_frame(&self) -> Option<[u8; 2]> {
        match &self.tail {
            Some(tail) => Some(tail.camera_frame()),
            None => None,
        }
    }

    #[must_use]
    pub const fn link_quality_alarm(&self) -> Option<u16> {
        match &self.tail {
            Some(tail) => tail.link_quality_alarm(),
            None => None,
        }
    }

    #[must_use]
    pub const fn rssi_dbm_alarm(&self) -> Option<i16> {
        match &self.tail {
            Some(tail) => tail.rssi_dbm_alarm(),
            None => None,
        }
    }
}

fn copy_values<T: Copy, const N: usize>(values: &[T]) -> Result<Vec<T, N, u8>, CapacityError> {
    Vec::from_slice(values).map_err(|_capacity_error| CapacityError::new(N, values.len()))
}

impl MspPayload for MspOsdConfig {
    const COMMAND_ID: u16 = MSP_OSD_CONFIG;
    const MIN_PAYLOAD_SIZE: usize = 14;

    fn payload_size(&self) -> usize {
        let extended_size = self.extended.map_or(0, |ext| {
            EXTENDED_SIZE.saturating_add(ext.tail.map_or(0, |tail| tail.encoded_size()))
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
        let item_positions = reader.read_u16_vec(item_count)?;
        let stat_count = usize::from(reader.read_u8()?);
        let statistics = reader.read_vec(stat_count)?;
        let timer_count = usize::from(reader.read_u8()?);
        let timers = reader.read_u16_vec(timer_count)?;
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
                tail: MspOsdConfigTail::from_reader_strict(&mut reader)?,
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
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_u8(self.flags)?;
        writer.write_u8(self.video_system)?;
        writer.write_u8(self.units)?;
        writer.write_u8(self.rssi_alarm)?;
        writer.write_u16(self.capacity_alarm)?;
        writer.write_u8(0)?;
        writer.write_u8_len(self.item_positions().len())?;
        writer.write_u16(self.altitude_alarm)?;
        for &position in self.item_positions() {
            writer.write_u16(position)?;
        }
        writer.write_len_prefixed_bytes(self.statistics())?;
        writer.write_u8_len(self.timers().len())?;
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
            if let Some(tail) = ext.tail {
                tail.write_to(&mut writer)?;
            }
        }
        Ok(writer.written())
    }
}

/// A setter request for `MSP_SET_OSD_CONFIG`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_SET_OSD_CONFIG")]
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

/// Optional trailing fields for [`MspSetOsdGeneralConfig`].
///
/// Betaflight decodes these fields based on remaining payload length; modeling
/// the valid combinations as an enum makes ambiguous wire layouts unrepresentable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum MspSetOsdGeneralTail {
    /// Profile index only (no warning masks).
    Profile { profile_index: u8 },
    /// 16-bit warning mask only.
    Warnings16 { enabled_warnings_low: u16 },
    /// 16-bit warning mask, profile index, and optional stick overlay mode.
    Warnings16Profile {
        enabled_warnings_low: u16,
        profile_index: u8,
        stick_overlay_mode: Option<u8>,
    },
    /// 16-bit and 32-bit warning masks (API 1.41+).
    Warnings32 {
        enabled_warnings_low: u16,
        enabled_warnings: u32,
    },
    /// 16-bit and 32-bit warning masks plus profile index.
    Warnings32Profile {
        enabled_warnings_low: u16,
        enabled_warnings: u32,
        profile_index: u8,
    },
    /// Full modern layout: warning masks, profile, stick overlay, and optional API 1.43–1.47 tail.
    Full {
        enabled_warnings_low: u16,
        enabled_warnings: u32,
        profile_index: u8,
        stick_overlay_mode: u8,
        tail: Option<MspOsdConfigTail>,
    },
}

impl MspSetOsdGeneralTail {
    #[must_use]
    pub const fn encoded_size(&self) -> usize {
        match *self {
            Self::Profile { .. } => 1,
            Self::Warnings16 { .. } => 2,
            Self::Warnings16Profile {
                stick_overlay_mode, ..
            } => {
                if stick_overlay_mode.is_some() {
                    4
                } else {
                    3
                }
            }
            Self::Warnings32 { .. } => 6,
            Self::Warnings32Profile { .. } => 7,
            Self::Full { tail, .. } => match tail {
                Some(tail) => 8usize.saturating_add(tail.encoded_size()),
                None => 8,
            },
        }
    }

    #[must_use]
    pub const fn enabled_warnings_low(&self) -> Option<u16> {
        match *self {
            Self::Profile { .. } => None,
            Self::Warnings16 {
                enabled_warnings_low,
            }
            | Self::Warnings16Profile {
                enabled_warnings_low,
                ..
            }
            | Self::Warnings32 {
                enabled_warnings_low,
                ..
            }
            | Self::Warnings32Profile {
                enabled_warnings_low,
                ..
            }
            | Self::Full {
                enabled_warnings_low,
                ..
            } => Some(enabled_warnings_low),
        }
    }

    #[must_use]
    pub const fn enabled_warnings(&self) -> Option<u32> {
        match *self {
            Self::Profile { .. } | Self::Warnings16 { .. } | Self::Warnings16Profile { .. } => None,
            Self::Warnings32 {
                enabled_warnings, ..
            }
            | Self::Warnings32Profile {
                enabled_warnings, ..
            }
            | Self::Full {
                enabled_warnings, ..
            } => Some(enabled_warnings),
        }
    }

    #[must_use]
    pub const fn profile_index(&self) -> Option<u8> {
        match *self {
            Self::Warnings16 { .. } | Self::Warnings32 { .. } => None,
            Self::Profile { profile_index }
            | Self::Warnings16Profile { profile_index, .. }
            | Self::Warnings32Profile { profile_index, .. }
            | Self::Full { profile_index, .. } => Some(profile_index),
        }
    }

    #[must_use]
    pub const fn stick_overlay_mode(&self) -> Option<u8> {
        match *self {
            Self::Profile { .. }
            | Self::Warnings16 { .. }
            | Self::Warnings32 { .. }
            | Self::Warnings32Profile { .. } => None,
            Self::Warnings16Profile {
                stick_overlay_mode, ..
            } => stick_overlay_mode,
            Self::Full {
                stick_overlay_mode, ..
            } => Some(stick_overlay_mode),
        }
    }

    #[must_use]
    pub const fn camera_frame(&self) -> Option<[u8; 2]> {
        match *self {
            Self::Full {
                tail: Some(tail), ..
            } => Some(tail.camera_frame()),
            _ => None,
        }
    }

    #[must_use]
    pub const fn link_quality_alarm(&self) -> Option<u16> {
        match *self {
            Self::Full {
                tail: Some(tail), ..
            } => tail.link_quality_alarm(),
            _ => None,
        }
    }

    #[must_use]
    pub const fn rssi_dbm_alarm(&self) -> Option<i16> {
        match *self {
            Self::Full {
                tail: Some(tail), ..
            } => tail.rssi_dbm_alarm(),
            _ => None,
        }
    }
}

/// General OSD settings for the `0xff` setter address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspSetOsdGeneralConfig {
    pub video_system: u8,
    pub units: u8,
    pub rssi_alarm: u8,
    pub capacity_alarm: u16,
    pub altitude_alarm: u16,
    pub tail: Option<MspSetOsdGeneralTail>,
}

impl MspSetOsdGeneralConfig {
    #[must_use]
    pub const fn enabled_warnings_low(&self) -> Option<u16> {
        match &self.tail {
            Some(tail) => tail.enabled_warnings_low(),
            None => None,
        }
    }

    #[must_use]
    pub const fn enabled_warnings(&self) -> Option<u32> {
        match &self.tail {
            Some(tail) => tail.enabled_warnings(),
            None => None,
        }
    }

    #[must_use]
    pub const fn profile_index(&self) -> Option<u8> {
        match &self.tail {
            Some(tail) => tail.profile_index(),
            None => None,
        }
    }

    #[must_use]
    pub const fn stick_overlay_mode(&self) -> Option<u8> {
        match &self.tail {
            Some(tail) => tail.stick_overlay_mode(),
            None => None,
        }
    }

    #[must_use]
    pub const fn camera_frame(&self) -> Option<[u8; 2]> {
        match &self.tail {
            Some(tail) => tail.camera_frame(),
            None => None,
        }
    }

    #[must_use]
    pub const fn link_quality_alarm(&self) -> Option<u16> {
        match &self.tail {
            Some(tail) => tail.link_quality_alarm(),
            None => None,
        }
    }

    #[must_use]
    pub const fn rssi_dbm_alarm(&self) -> Option<i16> {
        match &self.tail {
            Some(tail) => tail.rssi_dbm_alarm(),
            None => None,
        }
    }

    fn from_reader(reader: &mut PayloadReader<'_>) -> Result<Self, MspDecodeError> {
        let video_system = reader.read_u8()?;
        let units = reader.read_u8()?;
        let rssi_alarm = reader.read_u8()?;
        let capacity_alarm = reader.read_u16()?;
        reader.read_u16()?; // Unused fly-time alarm.
        let altitude_alarm = reader.read_u16()?;
        let tail = if reader.remaining_len() >= 2 {
            let enabled_warnings_low = reader.read_u16()?;
            if reader.remaining_len() >= 4 {
                let enabled_warnings = reader.read_u32()?;
                if reader.remaining_len() >= 1 {
                    let profile_index = reader.read_u8()?;
                    if reader.remaining_len() >= 1 {
                        let stick_overlay_mode = reader.read_u8()?;
                        let tail = MspOsdConfigTail::from_reader_lenient(reader)?;
                        Some(MspSetOsdGeneralTail::Full {
                            enabled_warnings_low,
                            enabled_warnings,
                            profile_index,
                            stick_overlay_mode,
                            tail,
                        })
                    } else {
                        Some(MspSetOsdGeneralTail::Warnings32Profile {
                            enabled_warnings_low,
                            enabled_warnings,
                            profile_index,
                        })
                    }
                } else {
                    Some(MspSetOsdGeneralTail::Warnings32 {
                        enabled_warnings_low,
                        enabled_warnings,
                    })
                }
            } else if reader.remaining_len() >= 1 {
                let profile_index = reader.read_u8()?;
                let stick_overlay_mode = reader.read_if_remaining(1, PayloadReader::read_u8)?;
                Some(MspSetOsdGeneralTail::Warnings16Profile {
                    enabled_warnings_low,
                    profile_index,
                    stick_overlay_mode,
                })
            } else {
                Some(MspSetOsdGeneralTail::Warnings16 {
                    enabled_warnings_low,
                })
            }
        } else if reader.remaining_len() >= 1 {
            Some(MspSetOsdGeneralTail::Profile {
                profile_index: reader.read_u8()?,
            })
        } else {
            None
        };
        Ok(Self {
            video_system,
            units,
            rssi_alarm,
            capacity_alarm,
            altitude_alarm,
            tail,
        })
    }

    fn payload_size(&self) -> usize {
        GENERAL_SIZE.saturating_add(self.tail.map_or(0, |tail| tail.encoded_size()))
    }

    fn write_to(&self, writer: &mut PayloadWriter<'_>) -> Result<(), MspEncodeError> {
        writer.write_u8(GENERAL_ADDRESS)?;
        writer.write_u8(self.video_system)?;
        writer.write_u8(self.units)?;
        writer.write_u8(self.rssi_alarm)?;
        writer.write_u16(self.capacity_alarm)?;
        writer.write_u16(0)?;
        writer.write_u16(self.altitude_alarm)?;
        if let Some(tail) = self.tail {
            match tail {
                MspSetOsdGeneralTail::Profile { profile_index } => {
                    writer.write_u8(profile_index)?;
                }
                MspSetOsdGeneralTail::Warnings16 {
                    enabled_warnings_low,
                } => {
                    writer.write_u16(enabled_warnings_low)?;
                }
                MspSetOsdGeneralTail::Warnings16Profile {
                    enabled_warnings_low,
                    profile_index,
                    stick_overlay_mode,
                } => {
                    writer.write_u16(enabled_warnings_low)?;
                    writer.write_u8(profile_index)?;
                    if let Some(mode) = stick_overlay_mode {
                        writer.write_u8(mode)?;
                    }
                }
                MspSetOsdGeneralTail::Warnings32 {
                    enabled_warnings_low,
                    enabled_warnings,
                } => {
                    writer.write_u16(enabled_warnings_low)?;
                    writer.write_u32(enabled_warnings)?;
                }
                MspSetOsdGeneralTail::Warnings32Profile {
                    enabled_warnings_low,
                    enabled_warnings,
                    profile_index,
                } => {
                    writer.write_u16(enabled_warnings_low)?;
                    writer.write_u32(enabled_warnings)?;
                    writer.write_u8(profile_index)?;
                }
                MspSetOsdGeneralTail::Full {
                    enabled_warnings_low,
                    enabled_warnings,
                    profile_index,
                    stick_overlay_mode,
                    tail,
                } => {
                    writer.write_u16(enabled_warnings_low)?;
                    writer.write_u32(enabled_warnings)?;
                    writer.write_u8(profile_index)?;
                    writer.write_u8(stick_overlay_mode)?;
                    if let Some(tail) = tail {
                        tail.write_to(writer)?;
                    }
                }
            }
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
                screen: reader.read_if_remaining(1, PayloadReader::read_u8)?,
            }),
        }
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        if let Self::Item { index, .. } = self
            && matches!(*index, GENERAL_ADDRESS | TIMER_ADDRESS)
        {
            return Err(MspEncodeError::InvalidPayload {
                command_id: Self::COMMAND_ID,
            });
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
