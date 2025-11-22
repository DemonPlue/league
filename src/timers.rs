use anyhow::Result;
use log::{info, warn};
use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

use crate::league::{GameState, Objective};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JungleTimers {
    pub dragon: Option<Timer>,
    pub baron: Option<Timer>,
    pub herald: Option<Timer>,
    pub blue_buff: HashMap<String, Timer>, // "ally", "enemy"
    pub red_buff: HashMap<String, Timer>,  // "ally", "enemy"
    pub wolves: HashMap<String, Timer>,
    pub gromp: HashMap<String, Timer>,
    pub scuttle_crab: HashMap<String, Timer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Timer {
    pub respawn_time: f32,
    pub last_kill_time: f32,
    pub duration: f32,
    pub team: i32,
}

impl Timer {
    pub fn new(respawn_time: f32, last_kill_time: f32, duration: f32, team: i32) -> Self {
        Self {
            respawn_time,
            last_kill_time,
            duration,
            team,
        }
    }

    pub fn time_until_respawn(&self, current_time: f32) -> f32 {
        let elapsed = current_time - self.last_kill_time;
        let remaining = self.duration - elapsed;
        remaining.max(0.0)
    }

    pub fn is_ready(&self, current_time: f32) -> bool {
        self.time_until_respawn(current_time) <= 0.0
    }

    pub fn is_urgent(&self, current_time: f32) -> bool {
        let remaining = self.time_until_respawn(current_time);
        remaining > 0.0 && remaining < 30.0
    }

    pub fn is_soon(&self, current_time: f32) -> bool {
        let remaining = self.time_until_respawn(current_time);
        remaining > 0.0 && remaining < 60.0
    }

    pub fn get_status(&self, current_time: f32) -> TimerStatus {
        let remaining = self.time_until_respawn(current_time);
        
        if remaining <= 0.0 {
            TimerStatus::Ready
        } else if remaining < 30.0 {
            TimerStatus::Urgent(remaining)
        } else if remaining < 60.0 {
            TimerStatus::Soon(remaining)
        } else {
            TimerStatus::Waiting(remaining)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TimerStatus {
    Ready,
    Urgent(f32),
    Soon(f32),
    Waiting(f32),
}

impl JungleTimers {
    pub fn new() -> Self {
        Self {
            dragon: None,
            baron: None,
            herald: None,
            blue_buff: HashMap::new(),
            red_buff: HashMap::new(),
            wolves: HashMap::new(),
            gromp: HashMap::new(),
            scuttle_crab: HashMap::new(),
        }
    }

    pub fn update(&mut self, game_state: &GameState) {
        if !game_state.is_in_game {
            self.reset();
            return;
        }

        let current_time = game_state.game_time;

        // Update objective timers
        for objective in &game_state.objectives {
            self.update_objective_timer(objective, current_time);
        }

        // Clean up old timers (remove timers that are too old)
        self.cleanup_old_timers(current_time);
    }

    fn update_objective_timer(&mut self, objective: &Objective, current_time: f32) {
        let team_key = if objective.team == game_state::ALLY_TEAM { "ally" } else { "enemy" };

        match objective.name.as_str() {
            "Dragon" => {
                if let Some(respawn_time) = objective.respawn_time {
                    self.dragon = Some(Timer::new(
                        respawn_time,
                        current_time,
                        360.0, // 6 minutes
                        objective.team,
                    ));
                }
            }
            "Baron" => {
                if let Some(respawn_time) = objective.respawn_time {
                    self.baron = Some(Timer::new(
                        respawn_time,
                        current_time,
                        360.0, // 6 minutes
                        objective.team,
                    ));
                }
            }
            "Herald" => {
                if let Some(respawn_time) = objective.respawn_time {
                    self.herald = Some(Timer::new(
                        respawn_time,
                        current_time,
                        300.0, // 5 minutes
                        objective.team,
                    ));
                }
            }
            "Blue Buff Top" | "Blue Buff Bot" => {
                if let Some(respawn_time) = objective.respawn_time {
                    self.blue_buff.insert(
                        team_key.to_string(),
                        Timer::new(respawn_time, current_time, 300.0, objective.team),
                    );
                }
            }
            "Red Buff Top" | "Red Buff Bot" => {
                if let Some(respawn_time) = objective.respawn_time {
                    self.red_buff.insert(
                        team_key.to_string(),
                        Timer::new(respawn_time, current_time, 300.0, objective.team),
                    );
                }
            }
            "Wolves" => {
                if let Some(respawn_time) = objective.respawn_time {
                    self.wolves.insert(
                        team_key.to_string(),
                        Timer::new(respawn_time, current_time, 120.0, objective.team),
                    );
                }
            }
            "Gromp" => {
                if let Some(respawn_time) = objective.respawn_time {
                    self.gromp.insert(
                        team_key.to_string(),
                        Timer::new(respawn_time, current_time, 120.0, objective.team),
                    );
                }
            }
            "Scuttle Crab" => {
                if let Some(respawn_time) = objective.respawn_time {
                    self.scuttle_crab.insert(
                        team_key.to_string(),
                        Timer::new(respawn_time, current_time, 180.0, objective.team),
                    );
                }
            }
            _ => {}
        }
    }

    fn cleanup_old_timers(&mut self, current_time: f32) {
        // Remove timers that are older than 10 minutes
        let max_age = 600.0;

        self.blue_buff.retain(|_, timer| {
            current_time - timer.last_kill_time < max_age
        });

        self.red_buff.retain(|_, timer| {
            current_time - timer.last_kill_time < max_age
        });

        self.wolves.retain(|_, timer| {
            current_time - timer.last_kill_time < max_age
        });

        self.gromp.retain(|_, timer| {
            current_time - timer.last_kill_time < max_age
        });

        self.scuttle_crab.retain(|_, timer| {
            current_time - timer.last_kill_time < max_age
        });
    }

    pub fn reset(&mut self) {
        self.dragon = None;
        self.baron = None;
        self.herald = None;
        self.blue_buff.clear();
        self.red_buff.clear();
        self.wolves.clear();
        self.gromp.clear();
        self.scuttle_crab.clear();
    }

    pub fn get_all_timers(&self, current_time: f32) -> Vec<(&str, TimerStatus)> {
        let mut timers = Vec::new();

        if let Some(ref timer) = self.dragon {
            timers.push(("Dragon", timer.get_status(current_time)));
        }

        if let Some(ref timer) = self.baron {
            timers.push(("Baron", timer.get_status(current_time)));
        }

        if let Some(ref timer) = self.herald {
            timers.push(("Herald", timer.get_status(current_time)));
        }

        for (team, timer) in &self.blue_buff {
            timers.push((format!("Blue Buff {}", team).as_str(), timer.get_status(current_time)));
        }

        for (team, timer) in &self.red_buff {
            timers.push((format!("Red Buff {}", team).as_str(), timer.get_status(current_time)));
        }

        for (team, timer) in &self.wolves {
            timers.push((format!("Wolves {}", team).as_str(), timer.get_status(current_time)));
        }

        for (team, timer) in &self.gromp {
            timers.push((format!("Gromp {}", team).as_str(), timer.get_status(current_time)));
        }

        for (team, timer) in &self.scuttle_crab {
            timers.push((format!("Scuttle {}", team).as_str(), timer.get_status(current_time)));
        }

        timers
    }

    pub fn get_urgent_timers(&self, current_time: f32) -> Vec<(&str, f32)> {
        let mut urgent = Vec::new();

        if let Some(ref timer) = self.dragon {
            if timer.is_urgent(current_time) {
                urgent.push(("Dragon", timer.time_until_respawn(current_time)));
            }
        }

        if let Some(ref timer) = self.baron {
            if timer.is_urgent(current_time) {
                urgent.push(("Baron", timer.time_until_respawn(current_time)));
            }
        }

        for (team, timer) in &self.blue_buff {
            if timer.is_urgent(current_time) {
                urgent.push((format!("Blue Buff {}", team).as_str(), timer.time_until_respawn(current_time)));
            }
        }

        for (team, timer) in &self.red_buff {
            if timer.is_urgent(current_time) {
                urgent.push((format!("Red Buff {}", team).as_str(), timer.time_until_respawn(current_time)));
            }
        }

        urgent
    }
}

pub mod game_state {
    pub const ALLY_TEAM: i32 = 100;
    pub const ENEMY_TEAM: i32 = 200;
}
