use crate::MspDecodeError;
use crate::MspDirection;
use crate::MspEncodeError;
use crate::MspFrame;
use crate::MspPayload;
use crate::codec::PayloadReader;
use crate::codec::PayloadWriter;
use crate::commands::MSP_BLACKBOX_CONFIG;
use crate::commands::MSP_DATAFLASH_READ;
use crate::commands::MSP_DATAFLASH_SUMMARY;
use crate::commands::MSP_SDCARD_SUMMARY;

/// Betaflight-format `MSP_BLACKBOX_CONFIG` reply.
///
/// Supports the 6-, 7-, and 11-byte layouts. Decoding ignores bytes after
/// the last known field and rejects a partial disabled-fields mask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_BLACKBOX_CONFIG")]
pub struct MspBlackboxConfig {
    /// Raw capability flags. Bit 0 indicates Blackbox support.
    pub flags: u8,
    /// Raw logging device ID.
    pub device: u8,
    /// Legacy rate numerator.
    pub rate_num: u8,
    /// Rate denominator reported by the firmware.
    pub rate_denom: u8,
    /// Ratio of the I-frame interval to the P-frame interval.
    pub p_ratio: u16,
    pub tail: Option<MspBlackboxConfigTail>,
}

/// Optional suffix of a Betaflight Blackbox configuration reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspBlackboxConfigTail {
    /// Firmware-specific sample-rate setting.
    pub sample_rate: u8,
    /// Bitmask of disabled log fields, added in MSP API 1.45.
    pub fields_disabled_mask: Option<u32>,
}

impl MspBlackboxConfig {
    const FLAG_SUPPORTED: u8 = 1 << 0;

    /// Returns whether the firmware reports Blackbox support.
    #[must_use]
    pub const fn is_supported(&self) -> bool {
        self.flags & Self::FLAG_SUPPORTED != 0
    }
}

impl MspPayload for MspBlackboxConfig {
    const COMMAND_ID: u16 = MSP_BLACKBOX_CONFIG;
    const MIN_PAYLOAD_SIZE: usize = 6;

    fn payload_size(&self) -> usize {
        match self.tail {
            None => 6,
            Some(MspBlackboxConfigTail {
                fields_disabled_mask: None,
                ..
            }) => 7,
            Some(_) => 11,
        }
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            flags: reader.read_u8()?,
            device: reader.read_u8()?,
            rate_num: reader.read_u8()?,
            rate_denom: reader.read_u8()?,
            p_ratio: reader.read_u16()?,
            tail: reader.read_if_remaining(1, |reader| {
                Ok(MspBlackboxConfigTail {
                    sample_rate: reader.read_u8()?,
                    fields_disabled_mask: reader.read_if_remaining(1, PayloadReader::read_u32)?,
                })
            })?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_u8(self.flags)?;
        writer.write_u8(self.device)?;
        writer.write_u8(self.rate_num)?;
        writer.write_u8(self.rate_denom)?;
        writer.write_u16(self.p_ratio)?;
        if let Some(tail) = self.tail {
            writer.write_u8(tail.sample_rate)?;
            if let Some(mask) = tail.fields_disabled_mask {
                writer.write_u32(mask)?;
            }
        }
        Ok(writer.written())
    }
}

/// Betaflight-format `MSP_DATAFLASH_SUMMARY` reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_DATAFLASH_SUMMARY")]
pub struct MspDataflashSummary {
    /// Raw flags. Bit 0 indicates readiness and bit 1 indicates support.
    pub flags: u8,
    /// Number of sectors reported for dataflash storage.
    pub sector_count: u32,
    pub total_size_bytes: u32,
    /// Current write offset, representing the number of bytes stored.
    pub used_size_bytes: u32,
}

impl MspDataflashSummary {
    const FLAG_READY: u8 = 1 << 0;
    const FLAG_SUPPORTED: u8 = 1 << 1;

    /// Returns whether the firmware reports dataflash support.
    #[must_use]
    pub const fn is_supported(&self) -> bool {
        self.flags & Self::FLAG_SUPPORTED != 0
    }

    /// Returns whether the firmware reports dataflash is ready.
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        self.flags & Self::FLAG_READY != 0
    }
}

impl MspPayload for MspDataflashSummary {
    const COMMAND_ID: u16 = MSP_DATAFLASH_SUMMARY;
    const MIN_PAYLOAD_SIZE: usize = 13;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            flags: reader.read_u8()?,
            sector_count: reader.read_u32()?,
            total_size_bytes: reader.read_u32()?,
            used_size_bytes: reader.read_u32()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_u8(self.flags)?;
        writer.write_u32(self.sector_count)?;
        writer.write_u32(self.total_size_bytes)?;
        writer.write_u32(self.used_size_bytes)?;
        Ok(writer.written())
    }
}

/// Request to read a block of Blackbox flash data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_DATAFLASH_READ")]
pub enum MspDataflashReadRequest {
    /// Uses the firmware's default block length of 128 bytes.
    DefaultLength { address: u32 },
    /// Requests an explicit byte count on INAV and Betaflight.
    WithLength { address: u32, length: u16 },
    /// Betaflight request with an explicit compression flag.
    ///
    /// Leave compression disabled to decode the reply with
    /// [`MspDataflashReadReplyRef`].
    WithCompressionFlag {
        address: u32,
        length: u16,
        allow_compression: bool,
    },
}

impl MspDataflashReadRequest {
    /// Returns the flash address to read from.
    #[must_use]
    pub const fn address(&self) -> u32 {
        match *self {
            Self::DefaultLength { address }
            | Self::WithLength { address, .. }
            | Self::WithCompressionFlag { address, .. } => address,
        }
    }

    /// Returns the byte count when the request specifies one.
    #[must_use]
    pub const fn length(&self) -> Option<u16> {
        match *self {
            Self::DefaultLength { .. } => None,
            Self::WithLength { length, .. } | Self::WithCompressionFlag { length, .. } => {
                Some(length)
            }
        }
    }

    /// Returns the compression flag when explicitly present in the request.
    #[must_use]
    pub const fn allow_compression(&self) -> Option<bool> {
        match *self {
            Self::WithCompressionFlag {
                allow_compression, ..
            } => Some(allow_compression),
            _ => None,
        }
    }
}

impl MspPayload for MspDataflashReadRequest {
    const COMMAND_ID: u16 = MSP_DATAFLASH_READ;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 4;

    fn payload_size(&self) -> usize {
        match self {
            Self::DefaultLength { .. } => 4,
            Self::WithLength { .. } => 6,
            Self::WithCompressionFlag { .. } => 7,
        }
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        let address = reader.read_u32()?;
        match data.len() {
            4 => Ok(Self::DefaultLength { address }),
            5 => Err(MspDecodeError::PayloadTooShort {
                command_id: Self::COMMAND_ID,
                required: 6,
                actual: 5,
            }),
            6 => Ok(Self::WithLength {
                address,
                length: reader.read_u16()?,
            }),
            7 => Ok(Self::WithCompressionFlag {
                address,
                length: reader.read_u16()?,
                allow_compression: reader.read_bool()?,
            }),
            _ => Err(MspDecodeError::InvalidPayload {
                command_id: Self::COMMAND_ID,
            }),
        }
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_u32(self.address())?;
        if let Some(length) = self.length() {
            writer.write_u16(length)?;
        }
        if let Some(allow_compression) = self.allow_compression() {
            writer.write_bool(allow_compression)?;
        }
        Ok(writer.written())
    }
}

/// Wire layout selected using the controller firmware and the request sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[non_exhaustive]
pub enum MspDataflashReadReplyFormat {
    /// INAV replies and Betaflight replies to an address-only request.
    /// Betaflight can zero-pad this form to 128 data bytes.
    AddressAndData,
    /// Betaflight replies to a request with an explicit length.
    /// The address is followed by a byte count and compression method.
    BetaflightExtended,
}

/// Borrowed uncompressed Blackbox data from an `MSP_DATAFLASH_READ` reply.
///
/// This view is decode-only. Select the [`MspDataflashReadReplyFormat`] using
/// the controller's firmware and the [`MspDataflashReadRequest`] sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_DATAFLASH_READ")]
pub struct MspDataflashReadReplyRef<'a> {
    /// Flash address echoed by the controller.
    pub address: u32,
    data: &'a [u8],
}

impl<'a> MspDataflashReadReplyRef<'a> {
    /// Selects dataflash read replies and reports remote or payload errors.
    #[must_use]
    pub fn decode_frame(
        frame: MspFrame<'a>,
        format: MspDataflashReadReplyFormat,
    ) -> Option<Result<Self, MspDecodeError>> {
        super::decode_reply(frame, MSP_DATAFLASH_READ, |payload| {
            Self::from_bytes(payload, format)
        })
    }

    /// Decodes a reply using the specified wire layout.
    ///
    /// # Errors
    ///
    /// Returns [`MspDecodeError::PayloadTooShort`] for truncated headers or
    /// chunks and [`MspDecodeError::InvalidPayload`] for an extended reply
    /// with a nonzero compression method or bytes beyond the declared count.
    pub fn from_bytes(
        payload: &'a [u8],
        format: MspDataflashReadReplyFormat,
    ) -> Result<Self, MspDecodeError> {
        let header_size = match format {
            MspDataflashReadReplyFormat::AddressAndData => 4,
            MspDataflashReadReplyFormat::BetaflightExtended => 7,
        };
        let mut reader = PayloadReader::with_min_size(MSP_DATAFLASH_READ, payload, header_size)?;
        let address = reader.read_u32()?;
        let data = match format {
            MspDataflashReadReplyFormat::AddressAndData => {
                reader.read_bytes(reader.remaining_len())?
            }
            MspDataflashReadReplyFormat::BetaflightExtended => {
                let length = usize::from(reader.read_u16()?);
                if reader.read_u8()? != 0 {
                    return Err(MspDecodeError::InvalidPayload {
                        command_id: MSP_DATAFLASH_READ,
                    });
                }
                let data = reader.read_bytes(length)?;
                if reader.remaining_len() != 0 {
                    return Err(MspDecodeError::InvalidPayload {
                        command_id: MSP_DATAFLASH_READ,
                    });
                }
                data
            }
        };
        Ok(Self { address, data })
    }

    /// Returns the flash bytes in the reply, including any legacy padding.
    #[must_use]
    pub const fn data(&self) -> &'a [u8] {
        self.data
    }
}

/// Betaflight-format `MSP_SDCARD_SUMMARY` reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_SDCARD_SUMMARY")]
pub struct MspSdCardSummary {
    /// Raw flags. Bit 0 indicates SD card support is enabled.
    pub flags: u8,
    /// Raw state code. Betaflight uses 0 for absent, 1 for fatal error,
    /// 2 for card initialization, 3 for filesystem initialization, and 4 for ready.
    pub state: u8,
    /// Raw filesystem error code.
    pub last_error: u8,
    /// Contiguous free space in KiB.
    pub free_space_kib: u32,
    /// Total card capacity in KiB.
    pub total_space_kib: u32,
}

impl MspSdCardSummary {
    const FLAG_SUPPORTED: u8 = 1 << 0;
    const STATE_READY: u8 = 4;

    /// Returns whether the firmware reports SD card support is enabled.
    #[must_use]
    pub const fn is_supported(&self) -> bool {
        self.flags & Self::FLAG_SUPPORTED != 0
    }

    /// Returns whether the firmware reports the card and filesystem are ready.
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        self.state == Self::STATE_READY
    }
}

impl MspPayload for MspSdCardSummary {
    const COMMAND_ID: u16 = MSP_SDCARD_SUMMARY;
    const MIN_PAYLOAD_SIZE: usize = 11;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            flags: reader.read_u8()?,
            state: reader.read_u8()?,
            last_error: reader.read_u8()?,
            free_space_kib: reader.read_u32()?,
            total_space_kib: reader.read_u32()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        writer.write_u8(self.flags)?;
        writer.write_u8(self.state)?;
        writer.write_u8(self.last_error)?;
        writer.write_u32(self.free_space_kib)?;
        writer.write_u32(self.total_space_kib)?;
        Ok(writer.written())
    }
}
