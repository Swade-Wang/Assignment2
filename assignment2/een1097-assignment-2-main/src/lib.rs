use serde::{Serialize, Deserialize};

#[derive(Serialize, Deserialize, Clone)]
pub struct Telemetry {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub speed: f32,
    pub dir_x: f32,
    pub dir_y: f32,
    pub status: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Control {
    pub command: String,
}