mod backpack;
mod displayport;
mod info;
mod osd;
mod passthrough;
mod power;
mod rc;
mod sensors;
mod telemetry;
mod vtx;

pub use backpack::MAX_BACKPACK_HEAD_TRACKING_CHANNELS;
pub use backpack::MspBackpackSetHeadTracking;
pub use backpack::MspBackpackSetPtr;
pub use backpack::MspBackpackSetRecordingState;
pub use displayport::MAX_DISPLAYPORT_GLYPHS;
pub use displayport::MspDisplayPort;
pub use displayport::MspDisplayPortWriteString;
pub use displayport::MspDisplayPortWriteStringRef;
pub use displayport::MspOsdCanvas;
pub use displayport::MspSetOsdCanvas;
pub use info::MAX_CRAFT_NAME_LEN;
pub use info::MAX_FLIGHT_MODE_EXT_BYTES;
pub use info::MspApiVersion;
pub use info::MspBoardInfo;
pub use info::MspFcVariant;
pub use info::MspFcVersion;
pub use info::MspFeatureConfig;
pub use info::MspName;
pub use info::MspPx4Status;
pub use info::MspRebootRequest;
pub use info::MspRebootResponse;
pub use info::MspSetName;
pub use info::MspStatus;
pub use info::MspStatusExtended;
pub use info::MspStatusTail;
pub use info::MspUid;
pub use osd::MAX_OSD_ITEMS;
pub use osd::MAX_OSD_STATS;
pub use osd::MAX_OSD_TIMERS;
pub use osd::MspOsdConfig;
pub use osd::MspOsdConfigExtended;
pub use osd::MspSetOsdConfig;
pub use osd::MspSetOsdGeneralConfig;
pub use passthrough::MspSetPassthroughRequest;
pub use passthrough::MspSetPassthroughResponse;
pub use power::MspAnalog;
pub use power::MspBatteryProfile;
pub use power::MspBatteryProfileRequest;
pub use power::MspBatteryState;
pub use rc::MAX_RC_CHANNELS;
pub use rc::MspRc;
pub use rc::MspRxMap;
pub use rc::MspSetRawRc;
pub use sensors::MspSensorGps;
pub use sensors::MspSensorOpticalFlow;
pub use sensors::MspSensorRangefinder;
pub use telemetry::MspAltitude;
pub use telemetry::MspAltitudeWithBarometer;
pub use telemetry::MspAttitude;
pub use telemetry::MspCompGps;
pub use telemetry::MspPx4RawGps;
pub use telemetry::MspRawGps;
pub use telemetry::MspRawGpsDop;
pub use telemetry::MspRawGpsExtended;
pub use telemetry::MspRawImu;
pub use vtx::MspSetVtxConfig;
pub use vtx::MspSetVtxDisarm;
pub use vtx::MspSetVtxPitMode;
pub use vtx::MspSetVtxPower;
pub use vtx::MspSetVtxTable;
pub use vtx::MspSetVtxTuning;
pub use vtx::MspVtxConfig;
pub use vtx::MspVtxConfigExtension;
pub use vtx::MspVtxTableDimensions;

use crate::MspDecode;
use crate::MspDecodeError;
use crate::MspDirection;
use crate::MspEncodeError;
use crate::MspFrame;
use crate::MspParser;
use crate::MspPayload;
use crate::MspVersion;
use crate::commands::MSP_ACC_CALIBRATION;
use crate::commands::MSP_ALTITUDE;
use crate::commands::MSP_ANALOG;
use crate::commands::MSP_API_VERSION;
use crate::commands::MSP_ATTITUDE;
use crate::commands::MSP_BATTERY_STATE;
use crate::commands::MSP_BOARD_INFO;
use crate::commands::MSP_COMP_GPS;
use crate::commands::MSP_DISPLAYPORT;
use crate::commands::MSP_EEPROM_WRITE;
use crate::commands::MSP_ELRS_BACKPACK_SET_HEAD_TRACKING;
use crate::commands::MSP_ELRS_BACKPACK_SET_PTR;
use crate::commands::MSP_ELRS_BACKPACK_SET_RECORDING_STATE;
use crate::commands::MSP_FC_VARIANT;
use crate::commands::MSP_FC_VERSION;
use crate::commands::MSP_FEATURE_CONFIG;
use crate::commands::MSP_NAME;
use crate::commands::MSP_OSD_CANVAS;
use crate::commands::MSP_OSD_CONFIG;
use crate::commands::MSP_RAW_GPS;
use crate::commands::MSP_RAW_IMU;
use crate::commands::MSP_RC;
use crate::commands::MSP_REBOOT;
use crate::commands::MSP_RX_MAP;
use crate::commands::MSP_SET_NAME;
use crate::commands::MSP_SET_OSD_CANVAS;
use crate::commands::MSP_SET_OSD_CONFIG;
use crate::commands::MSP_SET_PASSTHROUGH;
use crate::commands::MSP_SET_RAW_RC;
use crate::commands::MSP_SET_VTX_CONFIG;
use crate::commands::MSP_STATUS;
use crate::commands::MSP_UID;
use crate::commands::MSP_VTX_CONFIG;
use crate::commands::MSP2_BATTERY_PROFILE;
use crate::commands::MSP2_SENSOR_GPS;
use crate::commands::MSP2_SENSOR_OPTICALFLOW_MT;
use crate::commands::MSP2_SENSOR_RANGEFINDER_LIDARMT;
use crate::write_packet_to_buffer;
use crate::write_raw_frame_to_buffer;

/// Decodes a matched MSP command by dispatching on frame direction.
fn decode_command(
    command_id: u16,
    direction: MspDirection,
    decode_request: impl FnOnce() -> Result<MspMessage, MspDecodeError>,
    decode_response: impl FnOnce() -> Result<MspMessage, MspDecodeError>,
) -> Result<MspMessage, MspDecodeError> {
    match direction {
        MspDirection::Error => Err(MspDecodeError::RemoteError { command_id }),
        MspDirection::Request => decode_request(),
        MspDirection::Response => decode_response(),
    }
}

// Generates `TryFrom<&[u8]>` delegating to `MspPayload::from_bytes`.
macro_rules! impl_try_from_bytes {
    ($( $ty:ty ),* $(,)?) => {
        $(
            impl TryFrom<&[u8]> for $ty {
                type Error = MspDecodeError;

                fn try_from(payload: &[u8]) -> Result<Self, Self::Error> {
                    <$ty as MspPayload>::from_bytes(payload)
                }
            }
        )*
    };
}

// Each row declares the supported directions. A variant without a type has an empty payload.
macro_rules! define_msp_messages {
    (
        $(
            $command:ident => (
                $($request:ident $(($request_payload:ty))?)?
                $(, $response:ident $(($response_payload:ty))?)?
            )
        ),+ $(,)?
    ) => {
        const _: () = {
            $(
                $($(assert!(<$request_payload as MspPayload>::COMMAND_ID == $command);
                    assert!(matches!(<$request_payload as MspPayload>::DIRECTION, MspDirection::Request));)?)?
                $($(assert!(<$response_payload as MspPayload>::COMMAND_ID == $command);
                    assert!(matches!(<$response_payload as MspPayload>::DIRECTION, MspDirection::Response));)?)?
            )+
        };

        $(
            $($(impl_try_from_bytes!($request_payload);)?)?
            $($(impl_try_from_bytes!($response_payload);)?)?
        )+

        /// Supported MSP requests, responses, and setter acknowledgments.
        #[derive(Debug, Clone, PartialEq, Eq)]
        #[cfg_attr(feature = "defmt", derive(defmt::Format))]
        #[non_exhaustive]
        pub enum MspMessage {
            $(
                $($request $(($request_payload))?,)?
                $($response $(($response_payload))?,)?
            )+
        }

        impl MspMessage {
            /// Returns the MSP command ID implied by this message.
            #[must_use]
            pub const fn command_id(&self) -> u16 {
                match self {
                    $(
                        $(define_msp_messages!(@pattern $request $(($request_payload))?, _) => $command,)?
                        $(define_msp_messages!(@pattern $response $(($response_payload))?, _) => $command,)?
                    )+
                }
            }

            /// Returns the request or response direction implied by this message.
            #[must_use]
            pub const fn direction(&self) -> MspDirection {
                match self {
                    $(
                        $(define_msp_messages!(@pattern $request $(($request_payload))?, _) => {
                            MspDirection::Request
                        })?
                        $(define_msp_messages!(@pattern $response $(($response_payload))?, _) => {
                            MspDirection::Response
                        })?
                    )+
                }
            }

            fn encode_frame(
                &self,
                buffer: &mut [u8],
                version: MspVersion,
                flags: u8,
            ) -> Result<usize, MspEncodeError> {
                let direction = self.direction();
                match self {
                    $(
                        $(define_msp_messages!(@pattern $request $(($request_payload))?, payload) => {
                            define_msp_messages!(
                                @encode buffer, version, direction, flags, $command
                                $(, payload: $request_payload)?
                            )
                        })?
                        $(define_msp_messages!(@pattern $response $(($response_payload))?, payload) => {
                            define_msp_messages!(
                                @encode buffer, version, direction, flags, $command
                                $(, payload: $response_payload)?
                            )
                        })?
                    )+
                }
            }

            #[deny(unreachable_patterns)]
            fn decode_payload(
                command_id: u16,
                direction: MspDirection,
                payload: &[u8],
            ) -> Result<Self, MspDecodeError> {
                match command_id {
                    $(
                        $command => decode_command(
                            command_id,
                            direction,
                            || define_msp_messages!(
                                @decode_direction command_id, payload $(, $request $(($request_payload))?)?
                            ),
                            || define_msp_messages!(
                                @decode_direction command_id, payload $(, $response $(($response_payload))?)?
                            ),
                        ),
                    )+
                    _ => Err(MspDecodeError::UnsupportedCommand { command_id }),
                }
            }
        }
    };

    (@pattern $variant:ident, $binding:pat) => {
        Self::$variant
    };
    (@pattern $variant:ident ($ty:ty), $binding:pat) => {
        Self::$variant($binding)
    };

    (@encode $buffer:ident, $version:ident, $direction:ident, $flags:ident, $command:ident) => {
        write_raw_frame_to_buffer($buffer, $version, $direction, $flags, $command, &[])
    };
    (@encode $buffer:ident, $version:ident, $direction:ident, $flags:ident, $command:ident,
        $payload:ident: $ty:ty
    ) => {
        write_packet_to_buffer($buffer, $version, $direction, $flags, $payload)
    };

    (@decode $payload:ident, $variant:ident) => {
        Ok(Self::$variant)
    };
    (@decode $payload:ident, $variant:ident ($ty:ty)) => {
        <$ty as MspPayload>::from_bytes($payload).map(Self::$variant)
    };

    (@decode_direction $command_id:ident, $payload:ident) => {
        Err(MspDecodeError::UnsupportedCommand { command_id: $command_id })
    };
    (@decode_direction $command_id:ident, $payload:ident, $variant:ident $(($ty:ty))?) => {
        define_msp_messages!(@decode $payload, $variant $(($ty))?)
    };
}

define_msp_messages! {
    MSP_API_VERSION      => (ApiVersionRequest, ApiVersion(MspApiVersion)),
    MSP_FC_VARIANT       => (FcVariantRequest, FcVariant(MspFcVariant)),
    MSP_FC_VERSION       => (FcVersionRequest, FcVersion(MspFcVersion)),
    MSP_BOARD_INFO       => (BoardInfoRequest, BoardInfo(MspBoardInfo)),
    MSP_STATUS           => (StatusRequest, Status(MspStatus)),
    MSP_NAME             => (NameRequest, Name(MspName)),
    MSP_RAW_IMU          => (RawImuRequest, RawImu(MspRawImu)),
    MSP_ATTITUDE         => (AttitudeRequest, Attitude(MspAttitude)),
    MSP_ALTITUDE         => (AltitudeRequest, Altitude(MspAltitude)),
    MSP_RC               => (RcRequest, Rc(MspRc)),
    MSP_RX_MAP           => (RxMapRequest, RxMap(MspRxMap)),
    MSP_FEATURE_CONFIG   => (FeatureConfigRequest, FeatureConfig(MspFeatureConfig)),
    MSP_UID              => (UidRequest, Uid(MspUid)),
    MSP_RAW_GPS          => (RawGpsRequest, RawGps(MspRawGps)),
    MSP_COMP_GPS         => (CompGpsRequest, CompGps(MspCompGps)),
    MSP_ANALOG           => (AnalogRequest, Analog(MspAnalog)),
    MSP_BATTERY_STATE    => (BatteryStateRequest, BatteryState(MspBatteryState)),
    MSP2_BATTERY_PROFILE => (BatteryProfileRequest(MspBatteryProfileRequest), BatteryProfile(MspBatteryProfile)),
    MSP2_SENSOR_RANGEFINDER_LIDARMT => (SensorRangefinder(MspSensorRangefinder)),
    MSP2_SENSOR_OPTICALFLOW_MT => (SensorOpticalFlow(MspSensorOpticalFlow)),
    MSP2_SENSOR_GPS       => (SensorGps(MspSensorGps)),
    MSP_VTX_CONFIG       => (VtxConfigRequest, VtxConfig(MspVtxConfig)),
    MSP_SET_VTX_CONFIG   => (SetVtxConfig(MspSetVtxConfig), SetVtxConfigResponse),
    MSP_ELRS_BACKPACK_SET_HEAD_TRACKING => (BackpackSetHeadTracking(MspBackpackSetHeadTracking)),
    MSP_ELRS_BACKPACK_SET_PTR => (BackpackSetPtr(MspBackpackSetPtr)),
    MSP_ELRS_BACKPACK_SET_RECORDING_STATE => (BackpackSetRecordingState(MspBackpackSetRecordingState)),
    MSP_OSD_CONFIG       => (OsdConfigRequest),
    MSP_SET_OSD_CONFIG   => (SetOsdConfig(MspSetOsdConfig), SetOsdConfigResponse),
    MSP_DISPLAYPORT      => (, DisplayPort(MspDisplayPort)),
    MSP_SET_OSD_CANVAS   => (SetOsdCanvas(MspSetOsdCanvas), SetOsdCanvasResponse),
    MSP_OSD_CANVAS       => (OsdCanvasRequest, OsdCanvas(MspOsdCanvas)),
    MSP_SET_NAME         => (SetName(MspSetName), SetNameResponse),
    MSP_SET_RAW_RC       => (SetRawRc(MspSetRawRc), SetRawRcResponse),
    MSP_SET_PASSTHROUGH  => (SetPassthroughRequest(MspSetPassthroughRequest), SetPassthroughResponse(MspSetPassthroughResponse)),
    MSP_REBOOT           => (RebootRequest(MspRebootRequest), Reboot(MspRebootResponse)),
    MSP_ACC_CALIBRATION  => (AccCalibrationRequest, AccCalibrationResponse),
    MSP_EEPROM_WRITE     => (EepromWriteRequest, EepromWriteResponse),
}

impl_try_from_bytes!(
    MspAltitudeWithBarometer,
    MspOsdConfig,
    MspPx4RawGps,
    MspPx4Status
);

/// An owned decoded packet, independent of the parser and its input bytes.
///
/// Wire bytes, checksums, and ignored trailing payload bytes are not retained.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct MspPacket {
    pub version: MspVersion,
    pub flags: u8,
    pub message: MspMessage,
}

impl MspPacket {
    #[must_use]
    pub const fn command_id(&self) -> u16 {
        self.message.command_id()
    }

    #[must_use]
    pub const fn direction(&self) -> MspDirection {
        self.message.direction()
    }

    /// Validates a standalone wire frame slice and decodes it into an owned packet.
    ///
    /// # Errors
    ///
    /// Returns [`MspError::Frame`](crate::MspError::Frame) if `bytes` is not a complete,
    /// valid MSP frame, or [`MspError::Decode`](crate::MspError::Decode) if the command
    /// or payload cannot be decoded.
    pub fn from_frame_bytes(bytes: &[u8]) -> crate::Result<Self> {
        let frame = MspFrame::try_from(bytes)?;
        Ok(Self::try_from(frame)?)
    }

    /// Serializes this packet as a complete MSP wire frame into `buffer`,
    /// returning the total frame length in bytes.
    ///
    /// # Errors
    ///
    /// Returns [`MspEncodeError::BufferTooSmall`] if `buffer` cannot hold the complete wire frame,
    /// [`MspEncodeError::InvalidV1Command`] if `version` is [`MspVersion::V1`] and the command ID
    /// is at least 255, [`MspEncodeError::PayloadTooLarge`] if the payload exceeds wire limits,
    /// or [`MspEncodeError::InvalidPayload`] if the payload fields cannot be represented on the wire.
    pub fn to_bytes(&self, buffer: &mut [u8]) -> Result<usize, MspEncodeError> {
        self.message.encode_frame(buffer, self.version, self.flags)
    }
}

impl TryFrom<MspFrame<'_>> for MspPacket {
    type Error = MspDecodeError;

    /// Decodes the known command payload, ignoring extra trailing bytes on fixed-prefix
    /// responses. The frame is already validated, including checksums covering all
    /// declared payload bytes.
    fn try_from(frame: MspFrame<'_>) -> Result<Self, Self::Error> {
        let message =
            MspMessage::decode_payload(frame.command_id(), frame.direction(), frame.payload())?;
        Ok(Self {
            version: frame.version(),
            flags: frame.flags(),
            message,
        })
    }
}

impl TryFrom<&[u8]> for MspPacket {
    type Error = crate::MspError;

    fn try_from(bytes: &[u8]) -> crate::Result<Self> {
        Self::from_frame_bytes(bytes)
    }
}

impl<const N: usize> MspParser<N> {
    /// Decodes matching frames and skips unrelated frames.
    ///
    /// Matching payload errors and remote error replies are yielded as `Err`.
    /// The iterator can continue after an error. Incomplete input is buffered
    /// according to [`Self::next`]; create a new iterator for the next chunk.
    /// Dropping the iterator early leaves the input cursor at the first
    /// unconsumed byte.
    pub fn decode_matching<T: MspDecode>(
        &mut self,
        input: &mut &[u8],
    ) -> impl core::iter::FusedIterator<Item = Result<T, MspDecodeError>> {
        core::iter::from_fn(move || {
            while let Some(frame) = self.next(input) {
                if let Some(result) = T::decode_frame(frame) {
                    return Some(result);
                }
            }
            None
        })
        .fuse()
    }

    /// Consumes the next validated frame and decodes it into an owned packet.
    ///
    /// Use [`Self::next`] to read OSD settings replies and decode them with
    /// [`MspOsdConfig::try_from`].
    ///
    /// Incomplete input is retained according to the same spill-buffer rules
    /// as [`Self::next`].
    ///
    /// # Errors
    ///
    /// Decode errors consume one frame and allow parsing to continue.
    pub fn next_packet(&mut self, input: &mut &[u8]) -> Result<Option<MspPacket>, MspDecodeError> {
        self.next(input).map(MspPacket::try_from).transpose()
    }
}

/// Defines an enum and implements [`MspDecode`] for its payload variants.
///
/// Each variant wraps one [`MspPayload`]. Variants may share a command ID
/// when their directions differ. Variants can have doc comments and attributes.
/// Apply conditional compilation attributes to the macro invocation to gate
/// the enum and its implementation together.
///
/// ```compile_fail
/// uf_msp::msp_packet_enum! {
///     enum DuplicatePackets {
///         First(uf_msp::MspAttitude),
///         Second(uf_msp::MspAttitude),
///     }
/// }
/// ```
#[macro_export]
macro_rules! msp_packet_enum {
    (
        $(#[$attr:meta])*
        $vis:vis enum $name:ident {
            $($(#[$variant_attr:meta])* $variant:ident($payload:ty)),+ $(,)?
        }
    ) => {
        $(#[$attr])*
        $vis enum $name {
            $($(#[$variant_attr])* $variant($payload)),+
        }

        impl $crate::MspDecode for $name {
            fn decode_frame(
                frame: $crate::MspFrame<'_>,
            ) -> ::core::option::Option<::core::result::Result<Self, $crate::MspDecodeError>> {
                const _: () = {
                    let mut variants: &[(u16, u8)] = &[
                        $((
                            <$payload as $crate::MspPayload>::COMMAND_ID,
                            <$payload as $crate::MspPayload>::DIRECTION as u8,
                        )),+
                    ];
                    while let [first, remaining @ ..] = variants {
                        let mut others = remaining;
                        while let [other, rest @ ..] = others {
                            ::core::assert!(
                                first.0 != other.0 || first.1 != other.1,
                                "msp_packet_enum!: duplicate command and direction",
                            );
                            others = rest;
                        }
                        variants = remaining;
                    }
                };

                $(
                    if let ::core::option::Option::Some(result) =
                        <$payload as $crate::MspDecode>::decode_frame(frame)
                    {
                        return ::core::option::Option::Some(result.map(Self::$variant));
                    }
                )+
                ::core::option::Option::None
            }
        }
    };
}
