use eframe::egui;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use assignment2::{Telemetry, Control};

const SERVER: &str = "127.0.0.1:5050";
const BOUND: f32 = 500.0;

fn main() -> eframe::Result<()> {
    eframe::run_native(
        "Client",
        eframe::NativeOptions::default(),
        Box::new(|_| Ok(Box::new(App::new()))),
    )
}

struct Shared {
    x: f32,
    y: f32,
    speed: f32,
    dir_x: f32,
    dir_y: f32,
    auto: bool,
}

struct App {
    id: String,
    state: Arc<Mutex<Shared>>,
}

impl App {
    fn new() -> Self {
        let id = std::env::args().nth(1).unwrap_or("Cobot1".into());

        let state = Arc::new(Mutex::new(Shared {
            x: 100.0,
            y: 100.0,
            speed: 2.0,
            dir_x: 1.0,
            dir_y: 0.5,
            auto: true,
        }));

        let s1 = state.clone();
        let s2 = state.clone();
        let id_clone = id.clone();


        thread::spawn(move || {
            let mut stream = TcpStream::connect(SERVER).unwrap();
            let mut t: f32 = 0.0;

            loop {
                {
                    let mut st = s1.lock().unwrap();

                    if st.auto {
                        t += 0.1;

                        st.dir_x += (t.sin()) * 0.01;
                        st.dir_y += (t.cos()) * 0.01;

                        let mag = (st.dir_x.powi(2) + st.dir_y.powi(2)).sqrt().max(0.001);
                        st.dir_x /= mag;
                        st.dir_y /= mag;

                        st.x += st.dir_x * st.speed;
                        st.y += st.dir_y * st.speed;

                        if st.x <= 0.0 || st.x >= BOUND {
                            st.dir_x = -st.dir_x;
                        }
                        if st.y <= 0.0 || st.y >= BOUND {
                            st.dir_y = -st.dir_y;
                        }

                        st.x = st.x.clamp(0.0, BOUND);
                        st.y = st.y.clamp(0.0, BOUND);
                    }

                    let tel = Telemetry {
                        id: id_clone.clone(),
                        x: st.x,
                        y: st.y,
                        speed: st.speed,
                        dir_x: st.dir_x,
                        dir_y: st.dir_y,
                        status: "OK".into(),
                    };

                    let mut json = serde_json::to_string(&tel).unwrap();
                    json = format!("{:<1023}", json);

                    let _ = stream.write(json.as_bytes());
                }

                thread::sleep(Duration::from_millis(100));
            }
        });


        thread::spawn(move || {
            let mut stream = TcpStream::connect(SERVER).unwrap();
            let mut buf = [0u8; 1023];

            loop {
                if let Ok(n) = stream.read(&mut buf) {
                    if n > 0 {
                        if let Ok(ctrl) = serde_json::from_str::<Control>(
                            &String::from_utf8_lossy(&buf[..n]).trim()
                        ) {
                            if ctrl.command == "STOP" {
                                let mut st = s2.lock().unwrap();
                                st.auto = false;
                            }
                        }
                    }
                }
            }
        });

        Self { id, state }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {

        let mut st = self.state.lock().unwrap();

        egui::CentralPanel::default().show(ctx, |ui| {

            ui.heading(format!("Client {}", self.id));

            ui.add(egui::Slider::new(&mut st.x, 0.0..=500.0).text("X"));
            ui.add(egui::Slider::new(&mut st.y, 0.0..=500.0).text("Y"));
            ui.add(egui::Slider::new(&mut st.speed, 0.1..=10.0).text("Speed"));

            ui.horizontal(|ui| {
                ui.label("Direction:");
                ui.add(egui::DragValue::new(&mut st.dir_x));
                ui.add(egui::DragValue::new(&mut st.dir_y));
            });

            ui.checkbox(&mut st.auto, "Auto Move");
        });

        ctx.request_repaint_after(Duration::from_millis(50));
    }
}