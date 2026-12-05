use uf_msp::MspDecode;
use uf_msp::MspDecodeError;
use uf_msp::MspDirection;
use uf_msp::MspFrame;
use uf_msp::MspParser;
use uf_msp::MspPayload;
use uf_msp::MspVersion;
use uf_msp::crc8_dvbs2_slice;
use uf_msp::write_packet_to_buffer;

pub(super) const VERSIONS: [MspVersion; 3] = [MspVersion::V1, MspVersion::V2, MspVersion::V2OverV1];

pub(super) struct FrameFixture {
    pub(super) version: MspVersion,
}

impl FrameFixture {
    pub(super) const V1: Self = Self {
        version: MspVersion::V1,
    };
    pub(super) const V2: Self = Self {
        version: MspVersion::V2,
    };
    pub(super) const V2_OVER_V1: Self = Self {
        version: MspVersion::V2OverV1,
    };

    pub(super) fn wire(&self, direction: u8, command: u16, payload: &[u8]) -> Vec<u8> {
        wire(self.version, direction, command, payload)
    }
}

pub(super) fn wire(version: MspVersion, direction: u8, command: u16, payload: &[u8]) -> Vec<u8> {
    let mut inner = vec![0xa5];
    inner.extend_from_slice(&command.to_le_bytes());
    inner.extend_from_slice(&u16::try_from(payload.len()).unwrap().to_le_bytes());
    inner.extend_from_slice(payload);
    inner.push(crc8_dvbs2_slice(0, &inner));
    match version {
        MspVersion::V2 => {
            let mut bytes = vec![b'$', b'X', direction];
            bytes.extend(inner);
            bytes
        }
        MspVersion::V1 | MspVersion::V2OverV1 => {
            let (command, payload) = if version == MspVersion::V1 {
                (u8::try_from(command).unwrap(), payload)
            } else {
                (255, inner.as_slice())
            };
            let mut bytes = vec![b'$', b'M', direction];
            let jumbo = payload.len() >= 255;
            bytes.push(if jumbo {
                255
            } else {
                u8::try_from(payload.len()).unwrap()
            });
            bytes.push(command);
            let (header, body) = if version == MspVersion::V2OverV1 {
                payload.split_at(5)
            } else {
                (&[][..], payload)
            };
            bytes.extend_from_slice(header);
            if jumbo {
                bytes.extend_from_slice(&u16::try_from(payload.len()).unwrap().to_le_bytes());
            }
            bytes.extend_from_slice(body);
            bytes.push(bytes.iter().skip(3).fold(0, |sum, byte| sum ^ byte));
            bytes
        }
        _ => unreachable!(),
    }
}

pub(super) fn frame_flags(version: MspVersion) -> u8 {
    if version == MspVersion::V1 { 0 } else { 0xa5 }
}

pub(super) fn check_frame_roundtrip<P>(
    version: MspVersion,
    payload: &P,
    expected_payload: &[u8],
) -> Vec<u8>
where
    P: MspPayload + PartialEq + core::fmt::Debug,
{
    let expected_wire = wire(
        version,
        match P::DIRECTION {
            MspDirection::Request => b'<',
            MspDirection::Response => b'>',
            MspDirection::Error => b'!',
        },
        P::COMMAND_ID,
        expected_payload,
    );
    let flags = frame_flags(version);
    let mut buf = vec![0; expected_wire.len()];
    assert_eq!(
        write_packet_to_buffer(&mut buf, version, P::DIRECTION, flags, payload),
        Ok(expected_wire.len())
    );
    assert_eq!(buf, expected_wire);
    let frame = MspFrame::try_from(buf.as_slice()).unwrap();
    assert_eq!(frame.version(), version);
    assert_eq!(frame.flags(), flags);
    assert_eq!(&P::decode_frame(frame).unwrap().unwrap(), payload);
    expected_wire
}

pub(super) fn assert_packet_roundtrip<P>(
    versions: &[MspVersion],
    payload: &P,
    expected_payload: &[u8],
) where
    P: MspPayload + PartialEq + core::fmt::Debug,
{
    for &version in versions {
        let bytes = check_frame_roundtrip(version, payload, expected_payload);
        for split in [0, 1, bytes.len() / 2, bytes.len()] {
            let (first, second) = bytes.split_at(split);
            let packets = decode_chunks::<P, 128>([first, second]);
            assert!(
                matches!(packets.as_slice(), [Ok(decoded)] if decoded == payload),
                "{packets:?}"
            );
        }
    }
}

macro_rules! assert_packets_roundtrip {
    (&[ $(($message:expr, $bytes:expr $(,)?)),+ $(,)? ]) => {
        $crate::support::assert_packets_roundtrip!(&$crate::support::VERSIONS, &[ $(($message, $bytes)),+ ]);
    };
    ($versions:expr, &[ $(($message:expr, $bytes:expr $(,)?)),+ $(,)? ] $(,)?) => {
        $($crate::support::assert_packet_roundtrip($versions, &$message, &$bytes);)+
    };
}

pub(super) fn decode_chunks<'a, P: MspDecode, const N: usize>(
    chunks: impl IntoIterator<Item = &'a [u8]>,
) -> Vec<Result<P, MspDecodeError>> {
    let mut parser = MspParser::<N>::new();
    let mut packets = Vec::new();
    for mut chunk in chunks {
        packets.extend(parser.decode_matching::<P>(&mut chunk));
        assert!(chunk.is_empty());
    }
    packets
}

pub(super) use assert_packets_roundtrip;
