use anyhow::Result;
use eframe::{egui, epi};
use egui::{Color32, FontId, Vec2};
use log::{info, warn};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use tokio::time::interval;

mod config;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct JungleTimer {
    name: String,
    respawn_time: f32,
    last_kill: f32,
    duration: f32,
}

impl JungleTimer {
    fn new(name: String, duration: f32) -> Self {
        Self {
            name,
            respawn_time: 0.0,
            last_kill: 0.0,
            duration,
        }
    }

    fn update(&mut self, game_time: f32) {
        if self.last_kill > 0.0 {
            self.respawn_time = self.last_kill + self.duration;
        }
    }

    fn time_until_respawn(&self, current_time: f32) -> f32 {
        if self.last_kill == 0.0 {
            return -1.0; // Not killed yet
        }
        let respawn_time = self.last_kill + self.duration;
        respawn_time - current_time
    }

    fn get_status(&self, current_time: f32) -> TimerStatus {
        let remaining = self.time_until_respawn(current_time);
        
        if remaining <= 0.0 && self.last_kill > 0.0 {
            TimerStatus::Ready
        } else if remaining <= 0.0 {
            TimerStatus::Unknown
        } else if remaining < 30.0 {
            TimerStatus::Urgent(remaining)
        } else if remaining < 60.0 {
            TimerStatus::Soon(remaining)
        } else {
            TimerStatus::Waiting(remaining)
        }
    }
}

#[derive(Debug, Clone)]
enum TimerStatus {
    Ready,
    Urgent(f32),
    Soon(f32),
    Waiting(f32),
    Unknown,
}

struct LeagueOverlay {
    visible: bool,
    game_time: f32,
    is_in_game: bool,
    last_update: Instant,
    
    // Jungle timers
    dragon: JungleTimer,
    baron: JungleTimer,
    herald: JungleTimer,
    blue_buff_ally: JungleTimer,
    blue_buff_enemy: JungleTimer,
    red_buff_ally: JungleTimer,
    red_buff_enemy: JungleTimer,
    
    // Settings
    config: config::Config,
}

impl Default for LeagueOverlay {
    fn default() -> Self {
        Self {
            visible: true,
            game_time: 0.0,
            is_in_game: false,
            last_update: Instant::now(),
            dragon: JungleTimer::new("Dragon".to_string(), 360.0),
            baron: JungleTimer::new("Baron".to_string(), 360.0),
            herald: JungleTimer::new("Herald".to_string(), 300.0),
            blue_buff_ally: JungleTimer::new("Blue Buff".to_string(), 300.0),
            blue_buff_enemy: JungleTimer::new("Blue Buff".to_string(), 300.0),
            red_buff_ally: JungleTimer::new("Red Buff".to_string(), 300.0),
            red_buff_enemy: JungleTimer::new("Red Buff".to_string(), 300.0),
            config: config::Config::load_or_default(),
        }
    }
}

impl epi::App for LeagueOverlay {
    fn name(&self) -> &str {
        "League Overlay"
    }

    fn setup(&mut self, ctx: &egui::CtxRef, _frame: &epi::Frame) {
        // Configure dark theme
        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = Color32::from_rgba_premultiplied(20, 20, 20, 200);
        ctx.set_visuals(visuals);
        
        // Start background task
        self.start_background_task();
    }

    fn update(&mut self, ctx: &egui::CtxRef, frame: &epi::Frame) {
        // Update game state every 100ms
        if self.last_update.elapsed() >= Duration::from_millis(100) {
            self.update_game_state();
            self.last_update = Instant::now();
        }

        // Handle keyboard shortcuts
        if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.visible = !self.visible;
        }

        if !self.visible {
            return;
        }

        // Main overlay window
        egui::Window::new("🎮 League Overlay")
            .resizable(true)
            .default_size(Vec2::new(300.0, 500.0))
            .title_bar(true)
            .show(ctx, |ui| {
                self.render_main_ui(ui);
            });

        // Mini timers window
        egui::Window::new("⚡ Quick Timers")
            .resizable(false)
            .default_pos(Vec2::new(50.0, 50.0))
            .default_size(Vec2::new(200.0, 150.0))
            .title_bar(true)
            .show(ctx, |ui| {
                self.render_mini_ui(ui);
            });
    }
}

impl LeagueOverlay {
    fn start_background_task(&mut self) {
        // This would connect to League API in a real implementation
        // For now, we'll simulate game state
        info!("Starting background League API connection...");
    }

    fn update_game_state(&mut self) {
        // Simulate game time progression
        if self.is_in_game {
            self.game_time += 0.1; // 100ms = 0.1 seconds
        }

        // Update all timers
        self.dragon.update(self.game_time);
        self.baron.update(self.game_time);
        self.herald.update(self.game_time);
        self.blue_buff_ally.update(self.game_time);
        self.blue_buff_enemy.update(self.game_time);
        self.red_buff_ally.update(self.game_time);
        self.red_buff_enemy.update(self.game_time);

        // Simulate some objective kills for demonstration
        if self.game_time > 120.0 && self.dragon.last_kill == 0.0 {
            self.dragon.last_kill = 120.0;
            info!("Dragon killed at 2:00");
        }
        
        if self.game_time > 180.0 && self.blue_buff_ally.last_kill == 0.0 {
            self.blue_buff_ally.last_kill = 180.0;
            info!("Blue buff killed at 3:00");
        }
    }

    fn render_main_ui(&mut self, ui: &mut egui::Ui) {
        // Game status
        ui.horizontal(|ui| {
            ui.label("🎮 Status:");
            if self.is_in_game {
                ui.colored_label(Color32::GREEN, "In Game");
                ui.label(format!("⏱️ {:02}:{:02}", 
                    (self.game_time / 60.0) as i32,
                    (self.game_time % 60.0) as i32
                ));
            } else {
                ui.colored_label(Color32::YELLOW, "Waiting for game...");
                if ui.button("🚀 Start Demo").clicked() {
                    self.is_in_game = true;
                    self.game_time = 0.0;
                    info!("Demo game started");
                }
            }
        });
        
        ui.separator();

        // Epic objectives
        ui.heading("🐉 Epic Objectives");
        self.render_timer(ui, &self.dragon);
        self.render_timer(ui, &self.baron);
        self.render_timer(ui, &self.herald);
        
        ui.separator();

        // Jungle camps
        ui.heading("🌴 Jungle Camps");
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label("💙 Your Team:");
                self.render_timer(ui, &self.blue_buff_ally);
                self.render_timer(ui, &self.red_buff_ally);
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.label("❤️ Enemy Team:");
                self.render_timer(ui, &self.blue_buff_enemy);
                self.render_timer(ui, &self.red_buff_enemy);
            });
        });

        ui.separator();

        // Controls
        ui.heading("🎛️ Controls");
        ui.horizontal(|ui| {
            if ui.button("🔄 Reset").clicked() {
                self.reset_timers();
            }
            if ui.button("⏸️ Pause").clicked() {
                self.is_in_game = !self.is_in_game;
            }
        });
        
        ui.label("Press F1 to toggle overlay");
    }

    fn render_mini_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("⚡ Quick View");
        
        self.render_compact_timer(ui, &self.dragon);
        self.render_compact_timer(ui, &self.baron);
        self.render_compact_timer(ui, &self.blue_buff_ally);
        self.render_compact_timer(ui, &self.red_buff_ally);
    }

    fn render_timer(&self, ui: &mut egui::Ui, timer: &JungleTimer) {
        let status = timer.get_status(self.game_time);
        
        ui.horizontal(|ui| {
            ui.label(&timer.name);
            
            match status {
                TimerStatus::Ready => {
                    ui.colored_label(Color32::GREEN, "✅ READY");
                }
                TimerStatus::Urgent(seconds) => {
                    ui.colored_label(Color32::RED, format!("⚠️ {:.0}s", seconds));
                }
                TimerStatus::Soon(seconds) => {
                    ui.colored_label(Color32::YELLOW, format!("⏰ {:.0}s", seconds));
                }
                TimerStatus::Waiting(seconds) => {
                    ui.label(format!("⏳ {:.0}s", seconds));
                }
                TimerStatus::Unknown => {
                    ui.label("--:--");
                }
            }
        });
    }

    fn render_compact_timer(&self, ui: &mut egui::Ui, timer: &JungleTimer) {
        let status = timer.get_status(self.game_time);
        
        ui.horizontal(|ui| {
            ui.label(format!("{}:", timer.name));
            
            match status {
                TimerStatus::Ready => {
                    ui.colored_label(Color32::GREEN, "✅");
                }
                TimerStatus::Urgent(seconds) => {
                    ui.colored_label(Color32::RED, format!("{:.0}s", seconds));
                }
                TimerStatus::Soon(seconds) => {
                    ui.colored_label(Color32::YELLOW, format!("{:.0}s", seconds));
                }
                TimerStatus::Waiting(seconds) => {
                    ui.label(format!("{:.0}s", seconds));
                }
                TimerStatus::Unknown => {
                    ui.label("--");
                }
            }
        });
    }

    fn reset_timers(&mut self) {
        self.dragon.last_kill = 0.0;
        self.baron.last_kill = 0.0;
        self.herald.last_kill = 0.0;
        self.blue_buff_ally.last_kill = 0.0;
        self.blue_buff_enemy.last_kill = 0.0;
        self.red_buff_ally.last_kill = 0.0;
        self.red_buff_enemy.last_kill = 0.0;
        
        info!("All timers reset");
    }
}

fn main() -> Result<()> {
    env_logger::init();
    info!("Starting League Overlay...");

    // Configure window
    let options = eframe::NativeOptions {
        decorated: true,
        transparent: true,
        always_on_top: true,
        initial_window_size: Some(Vec2::new(400.0, 600.0)),
        ..Default::default()
    };

    // Run the application
    eframe::run_native(
        "League Overlay",
        options,
        Box::new(|_cc| Box::new(LeagueOverlay::default())),
    )?;

    Ok(())
}
