use crate::CapacityError;
use crate::MspDecodeError;
use crate::MspDirection;
use crate::MspEncodeError;
use crate::MspPayload;
use crate::codec::PayloadReader;
use crate::codec::PayloadWriter;
use crate::commands::MSP_API_VERSION;
use crate::commands::MSP_BOARD_INFO;
use crate::commands::MSP_BUILD_INFO;
use crate::commands::MSP_FC_VARIANT;
use crate::commands::MSP_FC_VERSION;
use crate::commands::MSP_FEATURE_CONFIG;
use crate::commands::MSP_NAME;
use crate::commands::MSP_REBOOT;
use crate::commands::MSP_SET_NAME;
use crate::commands::MSP_STATUS;
use crate::commands::MSP_STATUS_EX;
use crate::commands::MSP_UID;

/// Maximum craft name length in bytes transmitted by `MSP_NAME` / `MSP_SET_NAME`.
pub const MAX_CRAFT_NAME_LEN: usize = 16;

/// Maximum extended flight-mode flag bytes transmitted by `MSP_STATUS`.
pub const MAX_FLIGHT_MODE_EXT_BYTES: usize = 15;

/// `MSP_API_VERSION` response payload (`0x01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_API_VERSION")]
pub struct MspApiVersion {
    pub protocol_version: u8,
    pub api_version_major: u8,
    pub api_version_minor: u8,
}

impl MspPayload for MspApiVersion {
    const COMMAND_ID: u16 = MSP_API_VERSION;
    const MIN_PAYLOAD_SIZE: usize = 3;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            protocol_version: reader.read_u8()?,
            api_version_major: reader.read_u8()?,
            api_version_minor: reader.read_u8()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, Self::MIN_PAYLOAD_SIZE)?;
        writer.write_u8(self.protocol_version)?;
        writer.write_u8(self.api_version_major)?;
        writer.write_u8(self.api_version_minor)?;
        Ok(writer.written())
    }
}

/// `MSP_FC_VARIANT` response payload (`0x02`): 4-byte ASCII flight controller identifier (e.g. `*b"BTFL"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_FC_VARIANT")]
pub struct MspFcVariant {
    pub identifier: [u8; 4],
}

impl MspFcVariant {
    /// Returns the 4-byte identifier as a `&str` if it is valid UTF-8.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        core::str::from_utf8(&self.identifier).ok()
    }
}

impl MspPayload for MspFcVariant {
    const COMMAND_ID: u16 = MSP_FC_VARIANT;
    const MIN_PAYLOAD_SIZE: usize = 4;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            identifier: reader.read_array::<4>()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, Self::MIN_PAYLOAD_SIZE)?;
        writer.write_bytes(&self.identifier)?;
        Ok(writer.written())
    }
}

/// `MSP_FC_VERSION` response payload (`0x03`): 3-byte flight controller version (`major.minor.patch`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_FC_VERSION")]
pub struct MspFcVersion {
    pub major: u8,
    pub minor: u8,
    pub patch: u8,
}

impl MspPayload for MspFcVersion {
    const COMMAND_ID: u16 = MSP_FC_VERSION;
    const MIN_PAYLOAD_SIZE: usize = 3;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            major: reader.read_u8()?,
            minor: reader.read_u8()?,
            patch: reader.read_u8()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, Self::MIN_PAYLOAD_SIZE)?;
        writer.write_u8(self.major)?;
        writer.write_u8(self.minor)?;
        writer.write_u8(self.patch)?;
        Ok(writer.written())
    }
}

const MAX_BOARD_TARGET_NAME_LEN: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
enum BoardInfoTail {
    BoardType {
        board_type: u8,
    },
    TargetCapabilities {
        board_type: u8,
        target_capabilities: u8,
    },
    TargetName {
        board_type: u8,
        target_capabilities: u8,
        target_name: heapless::String<MAX_BOARD_TARGET_NAME_LEN, u8>,
    },
}

impl BoardInfoTail {
    fn encoded_size(&self) -> usize {
        match self {
            Self::BoardType { .. } => 1,
            Self::TargetCapabilities { .. } => 2,
            Self::TargetName { target_name, .. } => 3usize.saturating_add(target_name.len()),
        }
    }
}

/// Board identity prefix of a Betaflight MSP_BOARD_INFO response.
///
/// Older firmware can omit the board type, capabilities, and target name.
/// Target names are limited to 40 bytes to keep owned packets compact.
/// Fields after the target name are ignored.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_BOARD_INFO")]
pub struct MspBoardInfo {
    pub identifier: [u8; 4],
    pub hardware_revision: u16,
    tail: Option<BoardInfoTail>,
}

impl MspBoardInfo {
    /// Creates a board info response with only the 6-byte legacy prefix.
    #[must_use]
    pub const fn new(identifier: [u8; 4], hardware_revision: u16) -> Self {
        Self {
            identifier,
            hardware_revision,
            tail: None,
        }
    }

    /// Sets the board type, clearing any capabilities or target name.
    #[must_use]
    pub fn with_board_type(mut self, board_type: u8) -> Self {
        self.tail = Some(BoardInfoTail::BoardType { board_type });
        self
    }

    /// Sets the board type and target capabilities, clearing any target name.
    #[must_use]
    pub fn with_target_capabilities(mut self, board_type: u8, target_capabilities: u8) -> Self {
        self.tail = Some(BoardInfoTail::TargetCapabilities {
            board_type,
            target_capabilities,
        });
        self
    }

    /// Sets the board type, target capabilities, and target name.
    ///
    /// # Errors
    ///
    /// Returns a capacity error if `target_name` exceeds 40 bytes.
    pub fn with_target_name(
        mut self,
        board_type: u8,
        target_capabilities: u8,
        target_name: &str,
    ) -> Result<Self, CapacityError> {
        let mut stored = heapless::String::new();
        stored.push_str(target_name).map_err(|_capacity_error| {
            CapacityError::new(MAX_BOARD_TARGET_NAME_LEN, target_name.len())
        })?;
        self.tail = Some(BoardInfoTail::TargetName {
            board_type,
            target_capabilities,
            target_name: stored,
        });
        Ok(self)
    }

    #[must_use]
    pub const fn board_type(&self) -> Option<u8> {
        match &self.tail {
            None => None,
            Some(
                BoardInfoTail::BoardType { board_type }
                | BoardInfoTail::TargetCapabilities { board_type, .. }
                | BoardInfoTail::TargetName { board_type, .. },
            ) => Some(*board_type),
        }
    }

    #[must_use]
    pub const fn target_capabilities(&self) -> Option<u8> {
        match &self.tail {
            None | Some(BoardInfoTail::BoardType { .. }) => None,
            Some(
                BoardInfoTail::TargetCapabilities {
                    target_capabilities,
                    ..
                }
                | BoardInfoTail::TargetName {
                    target_capabilities,
                    ..
                },
            ) => Some(*target_capabilities),
        }
    }

    #[must_use]
    pub fn target_name(&self) -> Option<&str> {
        match &self.tail {
            Some(BoardInfoTail::TargetName { target_name, .. }) => Some(target_name.as_str()),
            None
            | Some(BoardInfoTail::BoardType { .. } | BoardInfoTail::TargetCapabilities { .. }) => {
                None
            }
        }
    }
}

impl MspPayload for MspBoardInfo {
    const COMMAND_ID: u16 = MSP_BOARD_INFO;
    const MIN_PAYLOAD_SIZE: usize = 6;

    fn payload_size(&self) -> usize {
        Self::MIN_PAYLOAD_SIZE
            .saturating_add(self.tail.as_ref().map_or(0, BoardInfoTail::encoded_size))
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        let identifier = reader.read_array::<4>()?;
        let hardware_revision = reader.read_u16()?;
        let tail = if reader.remaining_len() == 0 {
            None
        } else {
            let board_type = reader.read_u8()?;
            if reader.remaining_len() == 0 {
                Some(BoardInfoTail::BoardType { board_type })
            } else {
                let target_capabilities = reader.read_u8()?;
                if reader.remaining_len() == 0 {
                    Some(BoardInfoTail::TargetCapabilities {
                        board_type,
                        target_capabilities,
                    })
                } else {
                    Some(BoardInfoTail::TargetName {
                        board_type,
                        target_capabilities,
                        target_name: reader.read_len_prefixed_string()?,
                    })
                }
            }
        };
        Ok(Self {
            identifier,
            hardware_revision,
            tail,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_bytes(&self.identifier)?;
        writer.write_u16(self.hardware_revision)?;
        match &self.tail {
            None => {}
            Some(BoardInfoTail::BoardType { board_type }) => {
                writer.write_u8(*board_type)?;
            }
            Some(BoardInfoTail::TargetCapabilities {
                board_type,
                target_capabilities,
            }) => {
                writer.write_u8(*board_type)?;
                writer.write_u8(*target_capabilities)?;
            }
            Some(BoardInfoTail::TargetName {
                board_type,
                target_capabilities,
                target_name,
            }) => {
                writer.write_u8(*board_type)?;
                writer.write_u8(*target_capabilities)?;
                writer.write_len_prefixed_str(target_name.as_str())?;
            }
        }
        Ok(writer.written())
    }
}

/// Maximum build option IDs in a standard MSPv1 build-info response.
pub const MAX_BUILD_OPTIONS: usize = (254 - 26) / 2;

/// `MSP_BUILD_INFO` response, including the build option IDs sent by API 1.46+.
///
/// This owned payload can exceed the 64-byte budget for high-rate packet enums.
/// Decode it on demand with [`Self::try_from`] or
/// [`MspParser::decode_matching::<MspBuildInfo>`](crate::MspParser::decode_matching).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_BUILD_INFO")]
pub struct MspBuildInfo {
    pub build_date: [u8; 11],
    pub build_time: [u8; 8],
    pub git_revision: [u8; 7],
    build_options: heapless::Vec<u16, MAX_BUILD_OPTIONS, u8>,
}

impl MspBuildInfo {
    #[must_use]
    pub const fn new(build_date: [u8; 11], build_time: [u8; 8], git_revision: [u8; 7]) -> Self {
        Self {
            build_date,
            build_time,
            git_revision,
            build_options: heapless::Vec::new(),
        }
    }

    #[must_use]
    pub fn build_options(&self) -> &[u16] {
        self.build_options.as_slice()
    }

    /// Replaces the build options.
    ///
    /// # Errors
    /// Returns a capacity error if the input exceeds [`MAX_BUILD_OPTIONS`].
    /// On error, the previous build options are preserved.
    pub fn set_build_options(&mut self, options: &[u16]) -> Result<(), CapacityError> {
        self.build_options = heapless::Vec::from_slice(options)
            .map_err(|_capacity_error| CapacityError::new(MAX_BUILD_OPTIONS, options.len()))?;
        Ok(())
    }
}

impl MspPayload for MspBuildInfo {
    const COMMAND_ID: u16 = MSP_BUILD_INFO;
    const MIN_PAYLOAD_SIZE: usize = 26;

    fn payload_size(&self) -> usize {
        Self::MIN_PAYLOAD_SIZE.saturating_add(self.build_options.len().saturating_mul(2))
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        let option_bytes = data.len().saturating_sub(Self::MIN_PAYLOAD_SIZE);
        if option_bytes % 2 != 0 {
            return Err(MspDecodeError::InvalidPayload {
                command_id: Self::COMMAND_ID,
            });
        }
        Ok(Self {
            build_date: reader.read_array()?,
            build_time: reader.read_array()?,
            git_revision: reader.read_array()?,
            build_options: reader.read_u16_vec(option_bytes / 2)?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_bytes(&self.build_date)?;
        writer.write_bytes(&self.build_time)?;
        writer.write_bytes(&self.git_revision)?;
        for &option in self.build_options() {
            writer.write_u16(option)?;
        }
        Ok(writer.written())
    }
}

/// Craft name payload for `MSP_NAME` (`0x0A`) responses.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_NAME")]
pub struct MspName {
    name: heapless::String<MAX_CRAFT_NAME_LEN, u8>,
}

impl MspName {
    /// Copies a craft name into an owned response.
    ///
    /// # Errors
    ///
    /// Returns a capacity error if the name exceeds `MAX_CRAFT_NAME_LEN` bytes.
    pub fn new(name: &str) -> Result<Self, CapacityError> {
        copy_craft_name(name).map(|name| Self { name })
    }

    /// Returns the craft name.
    #[must_use]
    pub fn name(&self) -> &str {
        self.name.as_str()
    }
}

impl MspPayload for MspName {
    const COMMAND_ID: u16 = MSP_NAME;
    const MIN_PAYLOAD_SIZE: usize = 0;

    fn payload_size(&self) -> usize {
        self.name.len()
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        decode_craft_name(Self::COMMAND_ID, data).map(|name| Self { name })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_bytes(self.name.as_bytes())?;
        Ok(writer.written())
    }
}

/// Craft name setter request payload for `MSP_SET_NAME` (`0x0B`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_SET_NAME")]
pub struct MspSetName {
    name: heapless::String<MAX_CRAFT_NAME_LEN, u8>,
}

impl MspSetName {
    /// Copies a craft name into an owned request.
    ///
    /// # Errors
    ///
    /// Returns a capacity error if the name exceeds `MAX_CRAFT_NAME_LEN` bytes.
    pub fn new(name: &str) -> Result<Self, CapacityError> {
        copy_craft_name(name).map(|name| Self { name })
    }

    /// Returns the requested craft name.
    #[must_use]
    pub fn name(&self) -> &str {
        self.name.as_str()
    }
}

impl MspPayload for MspSetName {
    const COMMAND_ID: u16 = MSP_SET_NAME;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 0;

    fn payload_size(&self) -> usize {
        self.name.len()
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        decode_craft_name(Self::COMMAND_ID, data).map(|name| Self { name })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_bytes(self.name.as_bytes())?;
        Ok(writer.written())
    }
}

fn copy_craft_name(name: &str) -> Result<heapless::String<MAX_CRAFT_NAME_LEN, u8>, CapacityError> {
    let mut stored = heapless::String::new();
    stored
        .push_str(name)
        .map_err(|_capacity_error| CapacityError::new(MAX_CRAFT_NAME_LEN, name.len()))?;
    Ok(stored)
}

fn decode_craft_name(
    command_id: u16,
    data: &[u8],
) -> Result<heapless::String<MAX_CRAFT_NAME_LEN, u8>, MspDecodeError> {
    PayloadReader::new(command_id, data).read_remaining_string()
}

/// Cumulative trailing fields appended to [`MspStatusExtended`] in newer Betaflight releases.
///
/// Using an enum makes out-of-order extension combinations (such as a battery profile
/// without a core temperature or control-rate profile count) unrepresentable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum MspStatusTail {
    /// Betaflight 4.5 (initial API 1.46): 2-byte signed CPU core temperature in °C.
    CoreTemp { core_temp_celsius: i16 },
    /// Later API 1.46+: CPU core temperature and control-rate profile count.
    ControlRateProfileCount {
        core_temp_celsius: i16,
        control_rate_profile_count: u8,
    },
    /// Betaflight 4.6+ (API 1.48+): adds battery profile count and active battery profile index.
    BatteryProfile {
        core_temp_celsius: i16,
        control_rate_profile_count: u8,
        battery_profile_count: u8,
        current_battery_profile_index: u8,
    },
}

impl MspStatusTail {
    #[must_use]
    pub const fn encoded_size(&self) -> usize {
        match self {
            Self::CoreTemp { .. } => 2,
            Self::ControlRateProfileCount { .. } => 3,
            Self::BatteryProfile { .. } => 5,
        }
    }

    #[must_use]
    pub const fn core_temp_celsius(&self) -> i16 {
        match *self {
            Self::CoreTemp { core_temp_celsius }
            | Self::ControlRateProfileCount {
                core_temp_celsius, ..
            }
            | Self::BatteryProfile {
                core_temp_celsius, ..
            } => core_temp_celsius,
        }
    }

    #[must_use]
    pub const fn control_rate_profile_count(&self) -> Option<u8> {
        match *self {
            Self::CoreTemp { .. } => None,
            Self::ControlRateProfileCount {
                control_rate_profile_count,
                ..
            }
            | Self::BatteryProfile {
                control_rate_profile_count,
                ..
            } => Some(control_rate_profile_count),
        }
    }

    #[must_use]
    pub const fn battery_profile(&self) -> Option<(u8, u8)> {
        match *self {
            Self::CoreTemp { .. } | Self::ControlRateProfileCount { .. } => None,
            Self::BatteryProfile {
                battery_profile_count,
                current_battery_profile_index,
                ..
            } => Some((battery_profile_count, current_battery_profile_index)),
        }
    }
}

/// Optional trailing fields appended to `MSP_STATUS` in modern Betaflight API revisions.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspStatusExtended {
    pub average_system_load_percent: u16,
    pub gyro_cycle_time: u16,
    flight_mode_flags_ext: heapless::Vec<u8, MAX_FLIGHT_MODE_EXT_BYTES, u8>,
    pub arming_disable_flags_count: u8,
    pub arming_disable_flags: u32,
    pub config_state_flags: u8,
    pub tail: Option<MspStatusTail>,
}

impl MspStatusExtended {
    /// Returns the flight mode flag bytes following the first 32 bits.
    #[must_use]
    pub fn flight_mode_flags_ext(&self) -> &[u8] {
        self.flight_mode_flags_ext.as_slice()
    }

    /// Replaces the flight mode flag bytes following the first 32 bits.
    ///
    /// # Errors
    ///
    /// Returns a capacity error if the input exceeds `MAX_FLIGHT_MODE_EXT_BYTES`.
    /// On error, the previous flag bytes are preserved.
    pub fn set_flight_mode_flags_ext(&mut self, flags: &[u8]) -> Result<(), CapacityError> {
        self.flight_mode_flags_ext =
            heapless::Vec::from_slice(flags).map_err(|_capacity_error| {
                CapacityError::new(MAX_FLIGHT_MODE_EXT_BYTES, flags.len())
            })?;
        Ok(())
    }

    /// Returns the signed CPU core temperature in °C, if present (`API >= 1.46`).
    #[must_use]
    pub const fn core_temp_celsius(&self) -> Option<i16> {
        match &self.tail {
            Some(tail) => Some(tail.core_temp_celsius()),
            None => None,
        }
    }

    /// Returns the control-rate profile count, if present.
    #[must_use]
    pub const fn control_rate_profile_count(&self) -> Option<u8> {
        match &self.tail {
            Some(tail) => tail.control_rate_profile_count(),
            None => None,
        }
    }

    /// Returns `(battery_profile_count, current_battery_profile_index)`, if present (`API >= 1.48`).
    #[must_use]
    pub const fn battery_profile(&self) -> Option<(u8, u8)> {
        match &self.tail {
            Some(tail) => tail.battery_profile(),
            None => None,
        }
    }
}

/// `MSP_STATUS` response payload (`0x65`).
///
/// Supports both the classic 11-byte MultiWii/Cleanflight prefix and the modern
/// Betaflight extended status fields (variable flight mode bitmask, arming disable flags,
/// CPU temperature, and profile counts).
/// Use [`MspPx4Status`] for the short PX4 layout with gyro cycle time.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_STATUS")]
pub struct MspStatus {
    pub cycle_time_us: u16,
    pub i2c_error_count: u16,
    pub sensors: u16,
    pub flight_mode_flags: u32,
    pub current_pid_profile_index: u8,
    pub extended: Option<MspStatusExtended>,
}

const STATUS_PREFIX_SIZE: usize = 11;
const STATUS_EXTENSION_MIN_SIZE: usize = 11;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
struct StatusPrefix {
    cycle_time_us: u16,
    i2c_error_count: u16,
    sensors: u16,
    flight_mode_flags: u32,
    current_pid_profile_index: u8,
}

impl StatusPrefix {
    fn read(reader: &mut PayloadReader<'_>) -> Result<Self, MspDecodeError> {
        Ok(Self {
            cycle_time_us: reader.read_u16()?,
            i2c_error_count: reader.read_u16()?,
            sensors: reader.read_u16()?,
            flight_mode_flags: reader.read_u32()?,
            current_pid_profile_index: reader.read_u8()?,
        })
    }

    fn write(&self, writer: &mut PayloadWriter<'_>) -> Result<(), MspEncodeError> {
        writer.write_u16(self.cycle_time_us)?;
        writer.write_u16(self.i2c_error_count)?;
        writer.write_u16(self.sensors)?;
        writer.write_u32(self.flight_mode_flags)?;
        writer.write_u8(self.current_pid_profile_index)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
struct StatusBody {
    flight_mode_flags_ext: heapless::Vec<u8, MAX_FLIGHT_MODE_EXT_BYTES, u8>,
    arming_disable_flags_count: u8,
    arming_disable_flags: u32,
    config_state_flags: u8,
    tail: Option<MspStatusTail>,
}

impl StatusBody {
    fn read(reader: &mut PayloadReader<'_>) -> Result<Self, MspDecodeError> {
        let ext_len = usize::from(reader.read_u8()? & 0x0f);
        let flight_mode_flags_ext = reader.read_vec(ext_len)?;
        let arming_disable_flags_count = reader.read_u8()?;
        let arming_disable_flags = reader.read_u32()?;
        let config_state_flags = reader.read_u8()?;
        let tail = if reader.remaining_len() >= 5 {
            let core_temp_celsius = reader.read_i16()?;
            let control_rate_profile_count = reader.read_u8()?;
            let battery_profile_count = reader.read_u8()?;
            let current_battery_profile_index = reader.read_u8()?;
            Some(MspStatusTail::BatteryProfile {
                core_temp_celsius,
                control_rate_profile_count,
                battery_profile_count,
                current_battery_profile_index,
            })
        } else if reader.remaining_len() >= 3 {
            let core_temp_celsius = reader.read_i16()?;
            let control_rate_profile_count = reader.read_u8()?;
            Some(MspStatusTail::ControlRateProfileCount {
                core_temp_celsius,
                control_rate_profile_count,
            })
        } else if reader.remaining_len() >= 2 {
            let core_temp_celsius = reader.read_i16()?;
            Some(MspStatusTail::CoreTemp { core_temp_celsius })
        } else {
            None
        };

        Ok(Self {
            flight_mode_flags_ext,
            arming_disable_flags_count,
            arming_disable_flags,
            config_state_flags,
            tail,
        })
    }
}

fn write_status_body(
    writer: &mut PayloadWriter<'_>,
    flight_mode_flags_ext: &[u8],
    arming_disable_flags_count: u8,
    arming_disable_flags: u32,
    config_state_flags: u8,
    tail: Option<&MspStatusTail>,
) -> Result<(), MspEncodeError> {
    writer.write_len_prefixed_bytes(flight_mode_flags_ext)?;
    writer.write_u8(arming_disable_flags_count)?;
    writer.write_u32(arming_disable_flags)?;
    writer.write_u8(config_state_flags)?;
    if let Some(tail) = tail {
        match *tail {
            MspStatusTail::CoreTemp { core_temp_celsius } => {
                writer.write_i16(core_temp_celsius)?;
            }
            MspStatusTail::ControlRateProfileCount {
                core_temp_celsius,
                control_rate_profile_count,
            } => {
                writer.write_i16(core_temp_celsius)?;
                writer.write_u8(control_rate_profile_count)?;
            }
            MspStatusTail::BatteryProfile {
                core_temp_celsius,
                control_rate_profile_count,
                battery_profile_count,
                current_battery_profile_index,
            } => {
                writer.write_i16(core_temp_celsius)?;
                writer.write_u8(control_rate_profile_count)?;
                writer.write_u8(battery_profile_count)?;
                writer.write_u8(current_battery_profile_index)?;
            }
        }
    }
    Ok(())
}

impl From<MspStatusExtended> for StatusBody {
    fn from(extended: MspStatusExtended) -> Self {
        Self {
            flight_mode_flags_ext: extended.flight_mode_flags_ext,
            arming_disable_flags_count: extended.arming_disable_flags_count,
            arming_disable_flags: extended.arming_disable_flags,
            config_state_flags: extended.config_state_flags,
            tail: extended.tail,
        }
    }
}

fn extended_status_size(flags: &[u8], tail: Option<&MspStatusTail>) -> usize {
    (STATUS_PREFIX_SIZE + STATUS_EXTENSION_MIN_SIZE)
        .saturating_add(flags.len())
        .saturating_add(tail.map_or(0, MspStatusTail::encoded_size))
}

impl MspPayload for MspStatus {
    const COMMAND_ID: u16 = MSP_STATUS;
    const MIN_PAYLOAD_SIZE: usize = STATUS_PREFIX_SIZE;

    fn payload_size(&self) -> usize {
        self.extended
            .as_ref()
            .map_or(Self::MIN_PAYLOAD_SIZE, |ext| {
                extended_status_size(ext.flight_mode_flags_ext(), ext.tail.as_ref())
            })
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        let prefix = StatusPrefix::read(&mut reader)?;
        let extended = if reader.remaining_len() >= STATUS_EXTENSION_MIN_SIZE {
            let average_system_load_percent = reader.read_u16()?;
            let gyro_cycle_time = reader.read_u16()?;
            let body = StatusBody::read(&mut reader)?;
            Some(MspStatusExtended {
                average_system_load_percent,
                gyro_cycle_time,
                flight_mode_flags_ext: body.flight_mode_flags_ext,
                arming_disable_flags_count: body.arming_disable_flags_count,
                arming_disable_flags: body.arming_disable_flags,
                config_state_flags: body.config_state_flags,
                tail: body.tail,
            })
        } else {
            None
        };
        Ok(Self {
            cycle_time_us: prefix.cycle_time_us,
            i2c_error_count: prefix.i2c_error_count,
            sensors: prefix.sensors,
            flight_mode_flags: prefix.flight_mode_flags,
            current_pid_profile_index: prefix.current_pid_profile_index,
            extended,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        StatusPrefix {
            cycle_time_us: self.cycle_time_us,
            i2c_error_count: self.i2c_error_count,
            sensors: self.sensors,
            flight_mode_flags: self.flight_mode_flags,
            current_pid_profile_index: self.current_pid_profile_index,
        }
        .write(&mut writer)?;
        if let Some(ext) = &self.extended {
            writer.write_u16(ext.average_system_load_percent)?;
            writer.write_u16(ext.gyro_cycle_time)?;
            write_status_body(
                &mut writer,
                ext.flight_mode_flags_ext(),
                ext.arming_disable_flags_count,
                ext.arming_disable_flags,
                ext.config_state_flags,
                ext.tail.as_ref(),
            )?;
        }
        Ok(writer.written())
    }
}

/// Betaflight `MSP_STATUS_EX` response with the arming and configuration flags.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_STATUS_EX")]
pub struct MspStatusEx {
    prefix: StatusPrefix,
    average_system_load_percent: u16,
    pid_profile_count: u8,
    current_control_rate_profile_index: u8,
    body: StatusBody,
}

impl MspStatusEx {
    /// Converts the common status fields into an extended-status reply.
    ///
    /// If the input has only the classic status prefix, the additional fields
    /// start at their default values.
    #[must_use]
    pub fn from_status(
        status: MspStatus,
        pid_profile_count: u8,
        current_control_rate_profile_index: u8,
    ) -> Self {
        let extended = status.extended.unwrap_or_default();
        Self {
            prefix: StatusPrefix {
                cycle_time_us: status.cycle_time_us,
                i2c_error_count: status.i2c_error_count,
                sensors: status.sensors,
                flight_mode_flags: status.flight_mode_flags,
                current_pid_profile_index: status.current_pid_profile_index,
            },
            average_system_load_percent: extended.average_system_load_percent,
            pid_profile_count,
            current_control_rate_profile_index,
            body: StatusBody::from(extended),
        }
    }

    #[must_use]
    pub const fn cycle_time_us(&self) -> u16 {
        self.prefix.cycle_time_us
    }

    #[must_use]
    pub const fn i2c_error_count(&self) -> u16 {
        self.prefix.i2c_error_count
    }

    #[must_use]
    pub const fn sensors(&self) -> u16 {
        self.prefix.sensors
    }

    #[must_use]
    pub const fn flight_mode_flags(&self) -> u32 {
        self.prefix.flight_mode_flags
    }

    #[must_use]
    pub const fn current_pid_profile_index(&self) -> u8 {
        self.prefix.current_pid_profile_index
    }

    #[must_use]
    pub const fn pid_profile_count(&self) -> u8 {
        self.pid_profile_count
    }

    #[must_use]
    pub const fn current_control_rate_profile_index(&self) -> u8 {
        self.current_control_rate_profile_index
    }

    #[must_use]
    pub const fn average_system_load_percent(&self) -> u16 {
        self.average_system_load_percent
    }

    #[must_use]
    pub const fn arming_disable_flags_count(&self) -> u8 {
        self.body.arming_disable_flags_count
    }

    #[must_use]
    pub const fn arming_disable_flags(&self) -> u32 {
        self.body.arming_disable_flags
    }

    #[must_use]
    pub const fn config_state_flags(&self) -> u8 {
        self.body.config_state_flags
    }

    #[must_use]
    pub fn flight_mode_flags_ext(&self) -> &[u8] {
        self.body.flight_mode_flags_ext.as_slice()
    }

    #[must_use]
    pub const fn tail(&self) -> Option<&MspStatusTail> {
        self.body.tail.as_ref()
    }
}

impl MspPayload for MspStatusEx {
    const COMMAND_ID: u16 = MSP_STATUS_EX;
    const MIN_PAYLOAD_SIZE: usize = STATUS_PREFIX_SIZE + STATUS_EXTENSION_MIN_SIZE;

    fn payload_size(&self) -> usize {
        extended_status_size(self.flight_mode_flags_ext(), self.tail())
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            prefix: StatusPrefix::read(&mut reader)?,
            average_system_load_percent: reader.read_u16()?,
            pid_profile_count: reader.read_u8()?,
            current_control_rate_profile_index: reader.read_u8()?,
            body: StatusBody::read(&mut reader)?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        self.prefix.write(&mut writer)?;
        writer.write_u16(self.average_system_load_percent)?;
        writer.write_u8(self.pid_profile_count)?;
        writer.write_u8(self.current_control_rate_profile_index)?;
        write_status_body(
            &mut writer,
            self.flight_mode_flags_ext(),
            self.arming_disable_flags_count(),
            self.arming_disable_flags(),
            self.config_state_flags(),
            self.tail(),
        )?;
        Ok(writer.written())
    }
}

/// PX4 OSD layout for `MSP_STATUS`, with a gyro cycle time after the common prefix.
///
/// Select this type when the sender is known to be PX4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_STATUS")]
pub struct MspPx4Status {
    pub cycle_time_us: u16,
    pub i2c_error_count: u16,
    pub sensors: u16,
    pub flight_mode_flags: u32,
    pub current_pid_profile_index: u8,
    /// Gyro cycle time as transmitted. PX4 can send zero.
    pub gyro_cycle_time: u16,
}

impl MspPayload for MspPx4Status {
    const COMMAND_ID: u16 = MSP_STATUS;
    const MIN_PAYLOAD_SIZE: usize = 13;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            cycle_time_us: reader.read_u16()?,
            i2c_error_count: reader.read_u16()?,
            sensors: reader.read_u16()?,
            flight_mode_flags: reader.read_u32()?,
            current_pid_profile_index: reader.read_u8()?,
            gyro_cycle_time: reader.read_u16()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, Self::MIN_PAYLOAD_SIZE)?;
        writer.write_u16(self.cycle_time_us)?;
        writer.write_u16(self.i2c_error_count)?;
        writer.write_u16(self.sensors)?;
        writer.write_u32(self.flight_mode_flags)?;
        writer.write_u8(self.current_pid_profile_index)?;
        writer.write_u16(self.gyro_cycle_time)?;
        Ok(writer.written())
    }
}

/// Parameterized request payload for `MSP_REBOOT` (`0x44`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_REBOOT")]
pub struct MspRebootRequest {
    /// Optional reboot mode (`0` = firmware, `1` = ROM bootloader, `2` = MSC, `3` = MSC UTC, `4` = flash bootloader).
    pub mode: Option<u8>,
}

impl MspPayload for MspRebootRequest {
    const COMMAND_ID: u16 = MSP_REBOOT;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 0;

    fn payload_size(&self) -> usize {
        usize::from(self.mode.is_some())
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader = PayloadReader::new(Self::COMMAND_ID, data);
        let mode = reader.read_if_remaining(1, PayloadReader::read_u8)?;
        Ok(Self { mode })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        if let Some(mode) = self.mode {
            writer.write_u8(mode)?;
        }
        Ok(writer.written())
    }
}

/// Response payload for `MSP_REBOOT` (`0x44`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_REBOOT")]
pub struct MspRebootResponse {
    pub mode: u8,
    /// Present when `mode == MSP_REBOOT_MSC` (`2`) on targets with USB MSC support.
    pub msc_ready: Option<bool>,
}

impl MspPayload for MspRebootResponse {
    const COMMAND_ID: u16 = MSP_REBOOT;
    const MIN_PAYLOAD_SIZE: usize = 1;

    fn payload_size(&self) -> usize {
        if self.msc_ready.is_some() {
            Self::MIN_PAYLOAD_SIZE + 1
        } else {
            Self::MIN_PAYLOAD_SIZE
        }
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        let mode = reader.read_u8()?;
        let msc_ready = reader.read_if_remaining(1, PayloadReader::read_bool)?;
        Ok(Self { mode, msc_ready })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_u8(self.mode)?;
        if let Some(ready) = self.msc_ready {
            writer.write_bool(ready)?;
        }
        Ok(writer.written())
    }
}

/// The three 32-bit device identifier words returned by `MSP_UID`, in wire order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_UID")]
pub struct MspUid {
    pub words: [u32; 3],
}

impl MspPayload for MspUid {
    const COMMAND_ID: u16 = MSP_UID;
    const MIN_PAYLOAD_SIZE: usize = 12;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            words: [reader.read_u32()?, reader.read_u32()?, reader.read_u32()?],
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, Self::MIN_PAYLOAD_SIZE)?;
        for word in self.words {
            writer.write_u32(word)?;
        }
        Ok(writer.written())
    }
}

/// Firmware-specific enabled feature flags from `MSP_FEATURE_CONFIG`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_FEATURE_CONFIG")]
pub struct MspFeatureConfig {
    pub enabled_features: u32,
}

impl MspPayload for MspFeatureConfig {
    const COMMAND_ID: u16 = MSP_FEATURE_CONFIG;
    const MIN_PAYLOAD_SIZE: usize = 4;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            enabled_features: reader.read_u32()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, Self::MIN_PAYLOAD_SIZE)?;
        writer.write_u32(self.enabled_features)?;
        Ok(writer.written())
    }
}
