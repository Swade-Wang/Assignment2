use eframe::egui;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

use assignment2::{Telemetry, Control};

const BIND: &str = "127.0.0.1:5050";

#[derive(Clone)]
struct Cobot {
    id: String,
    x: f32,
    y: f32,
    trail: Vec<(f32, f32)>,
}

fn main() -> eframe::Result<()> {
    let state = Arc::new(Mutex::new(Vec::new()));
    let s = state.clone();

    thread::spawn(move || {
        let listener = TcpListener::bind(BIND).unwrap();
        for stream in listener.incoming() {
            let st = s.clone();
            thread::spawn(move || handle(stream.unwrap(), st));
        }
    });

    let mut options = eframe::NativeOptions::default();
    options.viewport.inner_size = Some(egui::vec2(900.0, 600.0));

    eframe::run_native(
        "Cobot Control Dashboard",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(App::new(state)))
        }),
    )
}

struct App {
    state: Arc<Mutex<Vec<Cobot>>>,
    paused: bool,
    zoom: f32,
    show_heat: bool,
}

impl App {
    fn new(state: Arc<Mutex<Vec<Cobot>>>) -> Self {
        Self {
            state,
            paused: false,
            zoom: 1.0,
            show_heat: true,
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {

        egui::SidePanel::left("side")
            .resizable(false)
            .default_width(220.0)
            .show(ctx, |ui| {

            ui.heading("Control");

            ui.add_space(10.0);

            if ui.button(if self.paused { "▶ Resume" } else { "⏸ Pause" }).clicked() {
                self.paused = !self.paused;
            }

            if ui.button("🧹 Clear Trails").clicked() {
                let mut data = self.state.lock().unwrap();
                for c in data.iter_mut() {
                    c.trail.clear();
                }
            }

            ui.add_space(10.0);
            ui.add(egui::Slider::new(&mut self.zoom, 0.5..=2.5).text("Zoom"));

            ui.checkbox(&mut self.show_heat, "Heatmap");

            ui.separator();
            ui.heading("Cobots");

            let data = self.state.lock().unwrap();

            for c in data.iter() {
                ui.group(|ui| {
                    ui.label(format!("ID: {}", c.id));
                    ui.label(format!("X: {:.1}", c.x));
                    ui.label(format!("Y: {:.1}", c.y));
                });
                ui.add_space(5.0);
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {

            let painter = ui.painter();

            let rect = ui.available_rect_before_wrap();


            painter.rect_stroke(
    rect,
    0.0,
    egui::Stroke::new(2.0, egui::Color32::DARK_GRAY),
    egui::StrokeKind::Outside,
);

            let data = self.state.lock().unwrap();

            for c in data.iter() {

                let color = match c.id.as_str() {
                    "Cobot1" => egui::Color32::from_rgb(255, 80, 80),
                    "Cobot2" => egui::Color32::from_rgb(80, 255, 120),
                    "Cobot3" => egui::Color32::from_rgb(80, 150, 255),
                    _ => egui::Color32::WHITE,
                };

                let pos = egui::pos2(
                    rect.left() + c.x * self.zoom,
                    rect.top() + c.y * self.zoom,
                );

                for w in c.trail.windows(2) {
                    painter.line_segment(
                        [
                            egui::pos2(rect.left() + w[0].0 * self.zoom, rect.top() + w[0].1 * self.zoom),
                            egui::pos2(rect.left() + w[1].0 * self.zoom, rect.top() + w[1].1 * self.zoom),
                        ],
                        egui::Stroke::new(1.0, color.gamma_multiply(0.4)),
                    );
                }


                if self.show_heat {
                    for other in data.iter() {
                        let d = ((c.x - other.x).powi(2) + (c.y - other.y).powi(2)).sqrt();
                        if d < 80.0 && c.id != other.id {
                            let alpha = (200.0 - d * 2.0).clamp(20.0, 200.0) as u8;
                            painter.circle_filled(
                                pos,
                                20.0,
                                egui::Color32::from_rgba_unmultiplied(255, 0, 0, alpha),
                            );
                        }
                    }
                }


                painter.circle_filled(pos, 6.0, color);


                painter.text(
                    pos + egui::vec2(6.0, -6.0),
                    egui::Align2::LEFT_TOP,
                    &c.id,
                    egui::FontId::proportional(14.0),
                    egui::Color32::WHITE,
                );
            }
        });

        if !self.paused {
            ctx.request_repaint();
        }
    }
}

fn handle(mut stream: TcpStream, state: Arc<Mutex<Vec<Cobot>>>) {
    let mut buffer = [0u8; 1023];

    loop {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                if let Ok(tel) = serde_json::from_str::<Telemetry>(
                    &String::from_utf8_lossy(&buffer[..n]).trim()
                ) {

                    let mut data = state.lock().unwrap();

                    let c = data.iter_mut().find(|c| c.id == tel.id);

                    match c {
                        Some(c) => {
                            c.x = tel.x;
                            c.y = tel.y;
                            c.trail.push((tel.x, tel.y));
                            if c.trail.len() > 10 {
                                c.trail.remove(0);
                            }
                        }
                        None => {
                            data.push(Cobot {
                                id: tel.id.clone(),
                                x: tel.x,
                                y: tel.y,
                                trail: vec![(tel.x, tel.y)],
                            });
                        }
                    }

                    if tel.x < 0.0 || tel.x > 500.0 || tel.y < 0.0 || tel.y > 500.0 {
                        let ctrl = Control { command: "STOP".into() };
                        let mut json = serde_json::to_string(&ctrl).unwrap();
                        json = format!("{:<1023}", json);
                        let _ = stream.write(json.as_bytes());
                    }
                }
            }
            Err(_) => break,
        }
    }
}