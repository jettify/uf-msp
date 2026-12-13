use uf_msp::MspParser;
use uf_msp::packets::MspOsdConfig;

fn main() {
    // MSP v1 OSD settings reply with two positions, three statistics, and two timers.
    let bytes = b"$M>\x27\x54\x61\x03\x01\x14\x34\x12\x00\x02\x78\x56\
                  \x12\x20\x34\x40\x03\x00\x01\x00\x02\x34\x12\x78\x56\
                  \x34\x12\x14\x34\x12\x78\x56\x03\x02\x04\x18\x0b\x46\x00\x9c\xff\x49";
    let mut parser = MspParser::<512>::new();
    let mut input = bytes.as_slice();

    for result in parser.decode_matching::<MspOsdConfig>(&mut input) {
        match result {
            Ok(config) => {
                println!("Packed item positions: {:#06x?}", config.item_positions());
                println!("Statistic states: {:?}", config.statistics());
                println!("Packed timers: {:#06x?}", config.timers());
            }
            Err(error) => eprintln!("{error}"),
        }
    }
}
