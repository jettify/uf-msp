use std::collections::VecDeque;
use std::error::Error;
use std::io::ErrorKind;
use std::sync::mpsc::Receiver;
use std::sync::mpsc::Sender;
use std::sync::mpsc::{self};
use std::thread;
use std::time::Duration;
use std::time::Instant;

use eframe::egui;
use egui_plot::Legend;
use egui_plot::Line;
use egui_plot::Plot;
use egui_plot::PlotBounds;
use egui_plot::PlotPoints;
use uf_msp::MspAttitude;
use uf_msp::MspDirection;
use uf_msp::MspParser;
use uf_msp::MspPayload;
use uf_msp::MspVersion;
use uf_msp::commands::MSP_ATTITUDE;
use uf_msp::write_request_to_buffer;

const WINDOW_SECONDS: f64 = 10.0;
const LOG_CAPACITY: usize = 200;

struct Event {
    line: String,
    sample: Option<(f64, f64, f64)>,
}

fn read_attitude(
    port_name: &str,
    tx: &Sender<Result<Event, String>>,
    ctx: &egui::Context,
) -> Result<(), Box<dyn Error>> {
    let mut port = serialport::new(port_name, 115_200)
        .timeout(Duration::from_millis(10))
        .dtr_on_open(true)
        .open()
        .map_err(|e| format!("Could not open {port_name}: {e}"))?;

    let mut req = [0; 16];
    let req_len = write_request_to_buffer(&mut req, MspVersion::V1, 0, MSP_ATTITUDE)?;
    let mut parser = MspParser::<256>::new();
    let mut buf = [0; 256];
    let start = Instant::now();
    let mut next_poll = start;
    let mut last_reply = start;

    while last_reply.elapsed() < Duration::from_secs(10) {
        let now = Instant::now();
        if now >= next_poll {
            port.write_all(&req[..req_len])?;
            next_poll = now + Duration::from_millis(50);
        }

        let len = match port.read(&mut buf) {
            Ok(n) => n,
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::Interrupted) => continue,
            Err(e) => return Err(e.into()),
        };

        let mut input = &buf[..len];
        while let Some(frame) = parser.next(&mut input) {
            let now = Instant::now();
            let t = now.duration_since(start).as_secs_f64();
            let id = frame.command_id();
            let name = if id == MSP_ATTITUDE {
                " MSP_ATTITUDE"
            } else {
                ""
            };
            let line = format!(
                "{t:7.3} s  {:?} {:?}  0x{id:04X}{name}  {:02X?}",
                frame.version(),
                frame.direction(),
                frame.payload(),
            );

            let sample = (id == MSP_ATTITUDE && frame.direction() == MspDirection::Response)
                .then(|| MspAttitude::from_bytes(frame.payload()).ok())
                .flatten()
                .map(|att| {
                    last_reply = now;
                    (
                        t,
                        f64::from(att.roll_decidegrees) / 10.0,
                        f64::from(att.pitch_decidegrees) / 10.0,
                    )
                });

            if tx.send(Ok(Event { line, sample })).is_err() {
                return Ok(());
            }
            ctx.request_repaint();
        }
    }
    Err(format!("No MSP_ATTITUDE replies on {port_name} for 10 seconds").into())
}

struct AttitudePlot {
    rx: Receiver<Result<Event, String>>,
    samples: VecDeque<(f64, f64, f64)>,
    log: VecDeque<String>,
    status: String,
}

impl eframe::App for AttitudePlot {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        for msg in self.rx.try_iter() {
            match msg {
                Ok(ev) => {
                    if self.log.len() == LOG_CAPACITY {
                        self.log.pop_front();
                    }
                    self.log.push_back(ev.line);
                    if let Some(sample) = ev.sample {
                        self.status.clear();
                        self.samples.push_back(sample);
                    }
                }
                Err(e) => self.status = e,
            }
        }

        let right = self
            .samples
            .back()
            .map_or(WINDOW_SECONDS, |s| s.0.max(WINDOW_SECONDS));
        let left = right - WINDOW_SECONDS;
        self.samples.retain(|s| s.0 >= left);

        let limit = self.samples.iter().fold(45.0_f64, |max, &(_, r, p)| {
            max.max(1.1 * r.abs().max(p.abs()))
        });
        let roll: PlotPoints<'_> = self.samples.iter().map(|&(t, r, _)| [t, r]).collect();
        let pitch: PlotPoints<'_> = self.samples.iter().map(|&(t, _, p)| [t, p]).collect();

        egui::Panel::bottom("packet_log")
            .exact_size(150.0)
            .show(ui, |ui| {
                ui.strong("Received MSP packets");
                ui.style_mut().override_text_style = Some(egui::TextStyle::Monospace);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                let row_h = ui.text_style_height(&egui::TextStyle::Monospace);
                egui::ScrollArea::both().stick_to_bottom(true).show_rows(
                    ui,
                    row_h,
                    self.log.len(),
                    |ui, rows| {
                        for line in self.log.range(rows) {
                            ui.label(line);
                        }
                    },
                );
            });

        egui::CentralPanel::default().show(ui, |ui| {
            if !self.status.is_empty() {
                ui.label(&self.status);
            }
            Plot::new("attitude")
                .legend(Legend::default())
                .x_axis_label("Elapsed time (s)")
                .y_axis_label("Angle (degrees)")
                .allow_drag(false)
                .allow_scroll(false)
                .allow_zoom(false)
                .show(ui, |plot| {
                    plot.set_plot_bounds(PlotBounds::from_min_max([left, -limit], [right, limit]));
                    plot.line(Line::new("Roll", roll).width(2.0));
                    plot.line(Line::new("Pitch", pitch).width(2.0));
                });
        });
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let port = std::env::args()
        .nth(1)
        .ok_or("Usage: cargo run --manifest-path examples/attitude/Cargo.toml -- <serial-port>")?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([800.0, 520.0])
            .with_min_inner_size([480.0, 360.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Flight controller attitude over MSP",
        options,
        Box::new(move |cc| {
            let (tx, rx) = mpsc::channel();
            let ctx = cc.egui_ctx.clone();
            let status = format!("Waiting for MSP data on {port}…");
            thread::spawn(move || {
                if let Err(e) = read_attitude(&port, &tx, &ctx) {
                    let _ = tx.send(Err(e.to_string()));
                    ctx.request_repaint();
                }
            });
            Ok(Box::new(AttitudePlot {
                rx,
                samples: VecDeque::new(),
                log: VecDeque::with_capacity(LOG_CAPACITY),
                status,
            }))
        }),
    )?;
    Ok(())
}
