use uf_msp::MspDirection;
use uf_msp::MspParser;
use uf_msp::MspVersion;
use uf_msp::packets::MspDisplayPort;
use uf_msp::packets::MspDisplayPortWriteString;
use uf_msp::write_packet_to_buffer;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let commands = [
        MspDisplayPort::Heartbeat,
        MspDisplayPort::ClearScreen,
        MspDisplayPort::WriteString(MspDisplayPortWriteString::new(2, 4, 0, b"Hello FPV")?),
        MspDisplayPort::DrawScreen,
    ];
    let mut parser = MspParser::<64>::new();
    let mut buffer = [0; 64];

    for command in commands {
        let len = write_packet_to_buffer(
            &mut buffer,
            MspVersion::V1,
            MspDirection::Response,
            0,
            &command,
        )?;
        let mut input = buffer
            .get(..len)
            .ok_or("frame exceeds the example buffer")?;
        for result in parser.decode_matching::<MspDisplayPort>(&mut input) {
            match result? {
                MspDisplayPort::WriteString(write) => {
                    println!(
                        "Write at row {}, column {}: {}",
                        write.row,
                        write.column,
                        String::from_utf8_lossy(write.glyph_bytes())
                    );
                }
                command => println!("{command:?}"),
            }
        }
    }
    Ok(())
}
