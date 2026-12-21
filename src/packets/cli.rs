use heapless::String;

use crate::MspDecodeError;
use crate::MspDirection;
use crate::MspEncodeError;
use crate::MspFrame;
use crate::MspPayload;
use crate::codec::PayloadReader;
use crate::codec::PayloadWriter;
use crate::commands::MSP2_CLI_COMMAND;
use crate::commands::MSP2_CLI_SETTING;
use crate::commands::MSP2_CLI_SETTING_INFO;
use crate::packets::decode_reply;

const SETTING_MAX_LEN: usize = 192;
const SETTING_INFO_MAX_LEN: usize = 128;
const COMMAND_MAX_LINE_LEN: usize = 127;
const OFFSET_SUFFIX_LEN: usize = 3;

/// A Betaflight `MSP2_CLI_SETTING` request.
///
/// Use a setting name to read its value, or `name = value` to change it.
/// The request contains the text bytes with no terminator.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP2_CLI_SETTING")]
pub struct MspCliSettingRequest {
    text: String<SETTING_MAX_LEN, u8>,
}

impl MspCliSettingRequest {
    /// Copies the request text into a standalone packet.
    ///
    /// # Errors
    ///
    /// Returns an error for empty text, a NUL byte, or more than 192 bytes.
    pub fn new(text: &str) -> Result<Self, MspDecodeError> {
        Self::from_bytes(text.as_bytes())
    }

    /// Returns the setting name or assignment.
    #[must_use]
    pub fn text(&self) -> &str {
        self.text.as_str()
    }
}

impl MspPayload for MspCliSettingRequest {
    const COMMAND_ID: u16 = MSP2_CLI_SETTING;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 1;

    fn payload_size(&self) -> usize {
        self.text.len()
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        Ok(Self {
            text: read_request_text(Self::COMMAND_ID, data)?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        write_request_text(buffer, self.text(), None)
    }
}

/// A Betaflight `MSP2_CLI_SETTING_INFO` request for metadata about a named setting.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP2_CLI_SETTING_INFO")]
pub struct MspCliSettingInfoRequest {
    name: String<SETTING_INFO_MAX_LEN, u8>,
    offset: Option<u16>,
}

impl MspCliSettingInfoRequest {
    /// Requests the metadata page at the given byte offset. `None` starts at zero.
    ///
    /// # Errors
    ///
    /// Returns an error for an empty name, a NUL byte, or an encoded request
    /// exceeding 128 bytes, including the three-byte suffix when present.
    pub fn new(name: &str, offset: Option<u16>) -> Result<Self, MspDecodeError> {
        let name = read_request_text(MSP2_CLI_SETTING_INFO, name.as_bytes())?;
        let requested = request_len(name.len(), offset);
        if requested > SETTING_INFO_MAX_LEN {
            return Err(MspDecodeError::CapacityExceeded {
                command_id: MSP2_CLI_SETTING_INFO,
                capacity: SETTING_INFO_MAX_LEN,
                requested,
            });
        }
        Ok(Self { name, offset })
    }

    /// Returns the setting name.
    #[must_use]
    pub fn name(&self) -> &str {
        self.name.as_str()
    }

    /// Returns the explicit byte offset if present.
    #[must_use]
    pub const fn offset(&self) -> Option<u16> {
        self.offset
    }
}

impl MspPayload for MspCliSettingInfoRequest {
    const COMMAND_ID: u16 = MSP2_CLI_SETTING_INFO;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 1;

    fn payload_size(&self) -> usize {
        request_len(self.name.len(), self.offset)
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let (name, offset) = split_request(Self::COMMAND_ID, data)?;
        let name = PayloadReader::new(Self::COMMAND_ID, name).read_remaining_str()?;
        Self::new(name, offset)
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        write_request_text(buffer, self.name(), self.offset)
    }
}

/// A Betaflight `MSP2_CLI_COMMAND` request to execute a command or page its output.
///
/// An omitted or zero offset executes the line. To retrieve later pages,
/// resend the same line with a nonzero byte offset before issuing another command.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP2_CLI_COMMAND")]
pub struct MspCliCommandRequest {
    line: String<COMMAND_MAX_LINE_LEN, u8>,
    offset: Option<u16>,
}

impl MspCliCommandRequest {
    /// Creates a request for a CLI command line and optional output offset.
    ///
    /// # Errors
    ///
    /// Returns an error for an empty line, a NUL byte, or a line over 127 bytes.
    pub fn new(line: &str, offset: Option<u16>) -> Result<Self, MspDecodeError> {
        Ok(Self {
            line: read_request_text(MSP2_CLI_COMMAND, line.as_bytes())?,
            offset,
        })
    }

    /// Returns the CLI command line.
    #[must_use]
    pub fn line(&self) -> &str {
        self.line.as_str()
    }

    /// Returns the explicit byte offset if present.
    #[must_use]
    pub const fn offset(&self) -> Option<u16> {
        self.offset
    }
}

impl MspPayload for MspCliCommandRequest {
    const COMMAND_ID: u16 = MSP2_CLI_COMMAND;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 1;

    fn payload_size(&self) -> usize {
        request_len(self.line.len(), self.offset)
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let (line, offset) = split_request(Self::COMMAND_ID, data)?;
        Ok(Self {
            line: read_request_text(Self::COMMAND_ID, line)?,
            offset,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        write_request_text(buffer, self.line(), self.offset)
    }
}

/// A borrowed Betaflight `MSP2_CLI_SETTING` reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP2_CLI_SETTING")]
pub struct MspCliSettingRef<'a> {
    text: &'a str,
}

impl<'a> MspCliSettingRef<'a> {
    /// Selects setting replies and reports remote or payload errors.
    #[must_use]
    pub fn decode_frame(frame: MspFrame<'a>) -> Option<Result<Self, MspDecodeError>> {
        decode_reply(frame, MSP2_CLI_SETTING, Self::try_from)
    }

    /// Returns the `name = value` text, or an empty string for a write
    /// acknowledged without an echo.
    #[must_use]
    pub const fn text(&self) -> &'a str {
        self.text
    }
}

impl<'a> TryFrom<&'a [u8]> for MspCliSettingRef<'a> {
    type Error = MspDecodeError;

    fn try_from(payload: &'a [u8]) -> Result<Self, Self::Error> {
        Ok(Self {
            text: PayloadReader::new(MSP2_CLI_SETTING, payload).read_remaining_str()?,
        })
    }
}

/// A borrowed page of Betaflight `MSP2_CLI_SETTING_INFO` metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP2_CLI_SETTING_INFO")]
pub struct MspCliSettingInfoRef<'a> {
    /// Total length of the metadata across all pages, in bytes.
    pub total_len: u16,
    page: &'a [u8],
}

impl<'a> MspCliSettingInfoRef<'a> {
    /// Selects setting metadata replies and reports remote or payload errors.
    #[must_use]
    pub fn decode_frame(frame: MspFrame<'a>) -> Option<Result<Self, MspDecodeError>> {
        decode_reply(frame, MSP2_CLI_SETTING_INFO, Self::try_from)
    }

    /// Returns raw bytes at the requested offset. A page can split a UTF-8
    /// sequence, so join pages before decoding them as text.
    #[must_use]
    pub const fn page(&self) -> &'a [u8] {
        self.page
    }
}

impl<'a> TryFrom<&'a [u8]> for MspCliSettingInfoRef<'a> {
    type Error = MspDecodeError;

    fn try_from(payload: &'a [u8]) -> Result<Self, Self::Error> {
        let mut reader = PayloadReader::with_min_size(MSP2_CLI_SETTING_INFO, payload, 2)?;
        let total_len = reader.read_u16()?;
        let page = read_page(MSP2_CLI_SETTING_INFO, reader, total_len)?;
        Ok(Self { total_len, page })
    }
}

/// A borrowed page of Betaflight `MSP2_CLI_COMMAND` output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP2_CLI_COMMAND")]
pub struct MspCliCommandRef<'a> {
    /// Total output bytes available for paging, including when output was truncated.
    pub total_len: u16,
    /// Raw reply flags, including any bits added by newer firmware.
    pub flags: u8,
    page: &'a [u8],
}

impl<'a> MspCliCommandRef<'a> {
    const FLAG_TRUNCATED: u8 = 1 << 0;
    const FLAG_REFUSED: u8 = 1 << 1;

    /// Selects CLI command replies and reports remote or payload errors.
    #[must_use]
    pub fn decode_frame(frame: MspFrame<'a>) -> Option<Result<Self, MspDecodeError>> {
        decode_reply(frame, MSP2_CLI_COMMAND, Self::try_from)
    }

    /// Returns raw output at the requested byte offset. Join pages before
    /// decoding them as text.
    #[must_use]
    pub const fn page(&self) -> &'a [u8] {
        self.page
    }

    /// Returns whether the full output exceeded the firmware's paging buffer.
    #[must_use]
    pub const fn is_truncated(&self) -> bool {
        self.flags & Self::FLAG_TRUNCATED != 0
    }

    /// Returns whether the firmware refused the command or the continuation
    /// did not match its buffered command.
    #[must_use]
    pub const fn is_refused(&self) -> bool {
        self.flags & Self::FLAG_REFUSED != 0
    }
}

impl<'a> TryFrom<&'a [u8]> for MspCliCommandRef<'a> {
    type Error = MspDecodeError;

    fn try_from(payload: &'a [u8]) -> Result<Self, Self::Error> {
        let mut reader = PayloadReader::with_min_size(MSP2_CLI_COMMAND, payload, 3)?;
        let total_len = reader.read_u16()?;
        let flags = reader.read_u8()?;
        let page = read_page(MSP2_CLI_COMMAND, reader, total_len)?;
        Ok(Self {
            total_len,
            flags,
            page,
        })
    }
}

fn read_request_text<const N: usize>(
    command_id: u16,
    data: &[u8],
) -> Result<String<N, u8>, MspDecodeError> {
    let mut reader = PayloadReader::with_min_size(command_id, data, 1)?;
    if data.contains(&0) {
        return Err(MspDecodeError::InvalidPayload { command_id });
    }
    reader.read_remaining_string()
}

fn split_request(command_id: u16, payload: &[u8]) -> Result<(&[u8], Option<u16>), MspDecodeError> {
    let mut parts = payload.splitn(2, |&byte| byte == 0);
    let text = parts.next().unwrap_or_default();
    match parts.next() {
        None => Ok((text, None)),
        Some([lo, hi]) => Ok((text, Some(u16::from_le_bytes([*lo, *hi])))),
        Some(_) => Err(MspDecodeError::InvalidPayload { command_id }),
    }
}

fn request_len(text_len: usize, offset: Option<u16>) -> usize {
    text_len.saturating_add(if offset.is_some() {
        OFFSET_SUFFIX_LEN
    } else {
        0
    })
}

fn write_request_text(
    buffer: &mut [u8],
    text: &str,
    offset: Option<u16>,
) -> Result<usize, MspEncodeError> {
    let mut writer = PayloadWriter::with_min_size(buffer, request_len(text.len(), offset))?;
    writer.write_bytes(text.as_bytes())?;
    if let Some(offset) = offset {
        writer.write_u8(0)?;
        writer.write_u16(offset)?;
    }
    Ok(writer.written())
}

fn read_page<'a>(
    command_id: u16,
    mut reader: PayloadReader<'a>,
    total_len: u16,
) -> Result<&'a [u8], MspDecodeError> {
    let page_len = reader.remaining_len();
    if page_len > usize::from(total_len) {
        return Err(MspDecodeError::InvalidPayload { command_id });
    }
    reader.read_bytes(page_len)
}
