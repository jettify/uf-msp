use crate::CapacityError;
use crate::MspDecodeError;
use crate::MspDirection;
use crate::MspEncodeError;
use crate::MspFrame;
use crate::MspPayload;
use crate::codec::PayloadReader;
use crate::codec::PayloadWriter;
use crate::commands::MSP_DISPLAYPORT;
use crate::commands::MSP_OSD_CANVAS;
use crate::commands::MSP_SET_OSD_CANVAS;

const HEARTBEAT: u8 = 0;
const RELEASE: u8 = 1;
const CLEAR_SCREEN: u8 = 2;
const WRITE_STRING: u8 = 3;
const DRAW_SCREEN: u8 = 4;
const OPTIONS: u8 = 5;
const SYSTEM_ELEMENT: u8 = 6;

/// Maximum raw glyph bytes stored in an owned DisplayPort write.
///
/// This accommodates Betaflight's 30-byte writes plus an optional NUL without
/// increasing the compact packet size. Use [`MspDisplayPortWriteStringRef`]
/// to read wider writes directly from an MSP frame.
pub const MAX_DISPLAYPORT_GLYPHS: usize = 31;

/// Glyph bytes and placement for a DisplayPort write-string operation.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspDisplayPortWriteString {
    pub row: u8,
    pub column: u8,
    /// Raw DisplayPort attribute byte, including the font bank and blink flag.
    pub attributes: u8,
    glyph_bytes: heapless::Vec<u8, MAX_DISPLAYPORT_GLYPHS, u8>,
}

impl MspDisplayPortWriteString {
    /// Copies raw glyph bytes. Zero bytes count toward the limit and are preserved.
    ///
    /// # Errors
    ///
    /// Returns a capacity error if the slice exceeds [`MAX_DISPLAYPORT_GLYPHS`].
    pub fn new(
        row: u8,
        column: u8,
        attributes: u8,
        glyph_bytes: &[u8],
    ) -> Result<Self, CapacityError> {
        let glyph_bytes = heapless::Vec::from_slice(glyph_bytes).map_err(|_capacity_error| {
            CapacityError::new(MAX_DISPLAYPORT_GLYPHS, glyph_bytes.len())
        })?;
        Ok(Self {
            row,
            column,
            attributes,
            glyph_bytes,
        })
    }

    /// Returns the glyph codes and any NUL terminator as transmitted.
    #[must_use]
    pub fn glyph_bytes(&self) -> &[u8] {
        self.glyph_bytes.as_slice()
    }
}

/// A DisplayPort write-string operation borrowed from a validated frame.
///
/// This view supports any glyph byte count carried by the frame, including HD
/// rows beyond the owned packet's capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspDisplayPortWriteStringRef<'a> {
    pub row: u8,
    pub column: u8,
    /// Raw DisplayPort attribute byte, including the font bank and blink flag.
    pub attributes: u8,
    glyph_bytes: &'a [u8],
}

impl<'a> MspDisplayPortWriteStringRef<'a> {
    /// Selects response-direction DisplayPort write-string frames.
    ///
    /// Unrelated frames return `None`. DisplayPort error frames and malformed
    /// write-string payloads yield a decode error.
    pub fn decode_frame(frame: MspFrame<'a>) -> Option<Result<Self, MspDecodeError>> {
        if frame.command_id() != MSP_DISPLAYPORT {
            return None;
        }
        match frame.direction() {
            MspDirection::Request => None,
            MspDirection::Error => Some(Err(MspDecodeError::RemoteError {
                command_id: MSP_DISPLAYPORT,
            })),
            MspDirection::Response => {
                let mut reader = PayloadReader::new(MSP_DISPLAYPORT, frame.payload());
                match reader.read_u8() {
                    Ok(WRITE_STRING) => Some(Self::read_fields(reader)),
                    Ok(_) => None,
                    Err(error) => Some(Err(error)),
                }
            }
        }
    }

    /// Borrows the glyph codes as transmitted, including any zero bytes.
    #[must_use]
    pub const fn glyph_bytes(&self) -> &'a [u8] {
        self.glyph_bytes
    }

    fn read_fields(mut reader: PayloadReader<'a>) -> Result<Self, MspDecodeError> {
        Ok(Self {
            row: reader.read_u8()?,
            column: reader.read_u8()?,
            attributes: reader.read_u8()?,
            glyph_bytes: reader.read_bytes(reader.remaining_len())?,
        })
    }
}

/// Drawing and setup operations sent by a flight controller over `MSP_DISPLAYPORT`.
///
/// These frames use the MSP response direction (`>`) even when sent unsolicited.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[non_exhaustive]
#[doc(alias = "MSP_DISPLAYPORT")]
pub enum MspDisplayPort {
    /// Claims the display and keeps it active.
    Heartbeat,
    /// Releases the display to the receiving device.
    Release,
    /// Clears the display's drawing buffer.
    ClearScreen,
    /// Writes glyphs to the drawing buffer.
    WriteString(MspDisplayPortWriteString),
    /// Presents the drawing buffer.
    DrawScreen,
    /// Selects the display font and resolution.
    SetOptions {
        /// Font index as understood by the receiving device.
        font: u8,
        /// Firmware-defined resolution code, such as 1 for 50×18 HD.
        resolution: u8,
    },
    /// Places a system element rendered by the receiving device.
    SystemElement {
        row: u8,
        column: u8,
        /// System element ID as understood by the receiving device.
        element: u8,
    },
}

impl MspPayload for MspDisplayPort {
    const COMMAND_ID: u16 = MSP_DISPLAYPORT;
    const MIN_PAYLOAD_SIZE: usize = 1;

    fn payload_size(&self) -> usize {
        match self {
            Self::Heartbeat | Self::Release | Self::ClearScreen | Self::DrawScreen => 1,
            Self::WriteString(write) => write.glyph_bytes().len().saturating_add(4),
            Self::SetOptions { .. } => 3,
            Self::SystemElement { .. } => 4,
        }
    }

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        let command = match reader.read_u8()? {
            HEARTBEAT => Self::Heartbeat,
            RELEASE => Self::Release,
            CLEAR_SCREEN => Self::ClearScreen,
            WRITE_STRING => {
                let write = MspDisplayPortWriteStringRef::read_fields(reader)?;
                Self::WriteString(
                    MspDisplayPortWriteString::new(
                        write.row,
                        write.column,
                        write.attributes,
                        write.glyph_bytes(),
                    )
                    .map_err(|error| MspDecodeError::CapacityExceeded {
                        command_id: Self::COMMAND_ID,
                        capacity: error.capacity,
                        requested: error.requested,
                    })?,
                )
            }
            DRAW_SCREEN => Self::DrawScreen,
            OPTIONS => Self::SetOptions {
                font: reader.read_u8()?,
                resolution: reader.read_u8()?,
            },
            SYSTEM_ELEMENT => Self::SystemElement {
                row: reader.read_u8()?,
                column: reader.read_u8()?,
                element: reader.read_u8()?,
            },
            _ => {
                return Err(MspDecodeError::InvalidPayload {
                    command_id: Self::COMMAND_ID,
                });
            }
        };
        Ok(command)
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, self.payload_size())?;
        match self {
            Self::Heartbeat => writer.write_u8(HEARTBEAT)?,
            Self::Release => writer.write_u8(RELEASE)?,
            Self::ClearScreen => writer.write_u8(CLEAR_SCREEN)?,
            Self::DrawScreen => writer.write_u8(DRAW_SCREEN)?,
            Self::WriteString(write) => {
                writer.write_bytes(&[WRITE_STRING, write.row, write.column, write.attributes])?;
                writer.write_bytes(write.glyph_bytes())?;
            }
            Self::SetOptions { font, resolution } => {
                writer.write_bytes(&[OPTIONS, *font, *resolution])?;
            }
            Self::SystemElement {
                row,
                column,
                element,
            } => {
                writer.write_bytes(&[SYSTEM_ELEMENT, *row, *column, *element])?;
            }
        }
        Ok(writer.written())
    }
}

/// Canvas size advertised by a display device using `MSP_SET_OSD_CANVAS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_SET_OSD_CANVAS")]
pub struct MspSetOsdCanvas {
    pub columns: u8,
    pub rows: u8,
}

impl MspPayload for MspSetOsdCanvas {
    const COMMAND_ID: u16 = MSP_SET_OSD_CANVAS;
    const DIRECTION: MspDirection = MspDirection::Request;
    const MIN_PAYLOAD_SIZE: usize = 2;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            columns: reader.read_u8()?,
            rows: reader.read_u8()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, Self::MIN_PAYLOAD_SIZE)?;
        writer.write_bytes(&[self.columns, self.rows])?;
        Ok(writer.written())
    }
}

/// Canvas size reported by a flight controller in an `MSP_OSD_CANVAS` response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[doc(alias = "MSP_OSD_CANVAS")]
pub struct MspOsdCanvas {
    pub columns: u8,
    pub rows: u8,
}

impl MspPayload for MspOsdCanvas {
    const COMMAND_ID: u16 = MSP_OSD_CANVAS;
    const MIN_PAYLOAD_SIZE: usize = 2;

    fn from_bytes(data: &[u8]) -> Result<Self, MspDecodeError> {
        let mut reader =
            PayloadReader::with_min_size(Self::COMMAND_ID, data, Self::MIN_PAYLOAD_SIZE)?;
        Ok(Self {
            columns: reader.read_u8()?,
            rows: reader.read_u8()?,
        })
    }

    fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        let mut writer = PayloadWriter::with_min_size(buffer, Self::MIN_PAYLOAD_SIZE)?;
        writer.write_bytes(&[self.columns, self.rows])?;
        Ok(writer.written())
    }
}
