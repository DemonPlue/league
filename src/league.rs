use anyhow::{Result, anyhow};
use log::{info, warn, error};
use serde::{Deserialize, Serialize};
use std::process;
use winapi::um::tlhelp32::{CreateToolhelp32Snapshot, Process32First, Process32Next, TH32CS_SNAPPROCESS};
use winapi::um::processthreadsapi::OpenProcess;
use winapi::um::handleapi::CloseHandle;
use winapi::um::memoryapi::{ReadProcessMemory, VirtualQueryEx};
use winapi::um::winnt::{PROCESS_VM_READ, MEMORY_BASIC_INFORMATION, PAGE_READWRITE};
use winapi::shared::ntdef::HANDLE;
use std::ptr;

use crate::memory::MemoryReader;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameState {
    pub is_in_game: bool,
    pub game_time: f32,
    pub player_team: i32,
    pub objectives: Vec<Objective>,
    pub players: Vec<Player>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Objective {
    pub name: String,
    pub team: i32,
    pub position: (f32, f32),
    pub respawn_time: Option<f32>,
    pub last_kill_time: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    pub name: String,
    pub champion: String,
    pub team: i32,
    pub position: (f32, f32),
    pub level: i32,
    pub kills: i32,
    pub deaths: i32,
    pub assists: i32,
}

pub struct LeagueClient {
    process_handle: Option<HANDLE>,
    memory_reader: MemoryReader,
    base_address: usize,
}

impl LeagueClient {
    pub fn new() -> Result<Self> {
        let process_handle = Self::find_league_process()?;
        let memory_reader = MemoryReader::new(process_handle);
        let base_address = Self::get_base_address(process_handle)?;

        info!("League process found, base address: 0x{:X}", base_address);

        Ok(Self {
            process_handle: Some(process_handle),
            memory_reader,
            base_address,
        })
    }

    fn find_league_process() -> Result<HANDLE> {
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot.is_null() {
                return Err(anyhow!("Failed to create process snapshot"));
            }

            let mut process_entry: winapi::um::tlhelp32::PROCESSENTRY32 = std::mem::zeroed();
            process_entry.dwSize = std::mem::size_of::<winapi::um::tlhelp32::PROCESSENTRY32>() as u32;

            if Process32First(snapshot, &mut process_entry) != 0 {
                loop {
                    let process_name = std::ffi::CStr::from_ptr(process_entry.szExeFile.as_ptr())
                        .to_string_lossy();
                    
                    if process_name.contains("League of Legends.exe") {
                        let handle = OpenProcess(PROCESS_VM_READ, 0, process_entry.th32ProcessID);
                        if !handle.is_null() {
                            CloseHandle(snapshot);
                            return Ok(handle);
                        }
                    }

                    if Process32Next(snapshot, &mut process_entry) == 0 {
                        break;
                    }
                }
            }

            CloseHandle(snapshot);
            Err(anyhow!("League of Legends process not found"))
        }
    }

    fn get_base_address(handle: HANDLE) -> Result<usize> {
        unsafe {
            let mut mbi: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
            let mut address = 0x10000000usize; // Typical start address for League

            while address < 0x7FFFFFFF {
                let result = VirtualQueryEx(
                    handle,
                    address as *const _,
                    &mut mbi,
                    std::mem::size_of::<MEMORY_BASIC_INFORMATION>(),
                );

                if result != 0 && mbi.State == winapi::um::winnt::MEM_COMMIT && 
                   mbi.Protect & PAGE_READWRITE != 0 {
                    // Check if this looks like League's main module
                    if let Ok(data) = self.read_memory::<[u8; 4]>(address) {
                        if data == [0x4D, 0x5A, 0x90, 0x00] { // MZ header
                            return Ok(address);
                        }
                    }
                }

                address += mbi.RegionSize as usize;
            }
        }

        Err(anyhow!("Failed to find League base address"))
    }

    pub async fn get_game_state(&self) -> Result<GameState> {
        if self.process_handle.is_none() {
            return Err(anyhow!("No League process available"));
        }

        // Read game state from memory
        let game_time = self.read_game_time()?;
        let is_in_game = game_time > 0.0;

        if !is_in_game {
            return Ok(GameState {
                is_in_game: false,
                game_time: 0.0,
                player_team: 0,
                objectives: vec![],
                players: vec![],
            });
        }

        // Read objectives
        let objectives = self.read_objectives()?;

        // Read players
        let players = self.read_players()?;

        // Get player team
        let player_team = self.get_player_team()?;

        Ok(GameState {
            is_in_game,
            game_time,
            player_team,
            objectives,
            players,
        })
    }

    fn read_game_time(&self) -> Result<f32> {
        // Game time offset (this needs to be updated for each League patch)
        const GAME_TIME_OFFSET: usize = 0x318E5A0; // Example offset
        
        unsafe {
            let mut game_time: f32 = 0.0;
            let address = self.base_address + GAME_TIME_OFFSET;
            
            let result = ReadProcessMemory(
                self.process_handle.unwrap(),
                address as *const _,
                &mut game_time as *mut _ as *mut _,
                std::mem::size_of::<f32>(),
                ptr::null_mut(),
            );

            if result == 0 {
                return Err(anyhow!("Failed to read game time"));
            }

            Ok(game_time)
        }
    }

    fn read_objectives(&self) -> Result<Vec<Objective>> {
        let mut objectives = Vec::new();

        // Read jungle camps (offsets need to be updated for each patch)
        let jungle_camps = [
            ("Blue Buff Top", 0x2E8A4B0, (6200.0, 2400.0)),
            ("Red Buff Top", 0x2E8A4C0, (10800.0, 2400.0)),
            ("Blue Buff Bot", 0x2E8A4D0, (6200.0, 13600.0)),
            ("Red Buff Bot", 0x2E8A4E0, (10800.0, 13600.0)),
            ("Dragon", 0x2E8A4F0, (8500.0, 8000.0)),
            ("Baron", 0x2E8A500, (5000.0, 10400.0)),
            ("Herald", 0x2E8A510, (5000.0, 10400.0)),
        ];

        for (name, offset, position) in jungle_camps.iter() {
            if let Ok(camp_state) = self.read_camp_state(self.base_address + offset) {
                objectives.push(Objective {
                    name: name.to_string(),
                    team: camp_state.team,
                    position: *position,
                    respawn_time: camp_state.respawn_time,
                    last_kill_time: camp_state.last_kill_time,
                });
            }
        }

        Ok(objectives)
    }

    fn read_camp_state(&self, address: usize) -> Result<CampState> {
        unsafe {
            let mut state: CampState = std::mem::zeroed();
            
            let result = ReadProcessMemory(
                self.process_handle.unwrap(),
                address as *const _,
                &mut state as *mut _ as *mut _,
                std::mem::size_of::<CampState>(),
                ptr::null_mut(),
            );

            if result == 0 {
                return Err(anyhow!("Failed to read camp state"));
            }

            Ok(state)
        }
    }

    fn read_players(&self) -> Result<Vec<Player>> {
        let mut players = Vec::new();
        
        // Read player list (offset needs to be updated for each patch)
        const PLAYER_LIST_OFFSET: usize = 0x318E5B0;
        
        for i in 0..10 { // Max 10 players
            let player_offset = PLAYER_LIST_OFFSET + (i * std::mem::size_of::<PlayerData>());
            if let Ok(player_data) = self.read_player_data(self.base_address + player_offset) {
                if !player_data.name.is_empty() {
                    players.push(Player {
                        name: player_data.name,
                        champion: player_data.champion,
                        team: player_data.team,
                        position: (player_data.x, player_data.y),
                        level: player_data.level,
                        kills: player_data.kills,
                        deaths: player_data.deaths,
                        assists: player_data.assists,
                    });
                }
            }
        }

        Ok(players)
    }

    fn read_player_data(&self, address: usize) -> Result<PlayerData> {
        unsafe {
            let mut data: PlayerData = std::mem::zeroed();
            
            let result = ReadProcessMemory(
                self.process_handle.unwrap(),
                address as *const _,
                &mut data as *mut _ as *mut _,
                std::mem::size_of::<PlayerData>(),
                ptr::null_mut(),
            );

            if result == 0 {
                return Err(anyhow!("Failed to read player data"));
            }

            Ok(data)
        }
    }

    fn get_player_team(&self) -> Result<i32> {
        // Read local player team
        const LOCAL_PLAYER_OFFSET: usize = 0x318E5C0;
        
        unsafe {
            let mut team: i32 = 0;
            let address = self.base_address + LOCAL_PLAYER_OFFSET;
            
            let result = ReadProcessMemory(
                self.process_handle.unwrap(),
                address as *const _,
                &mut team as *mut _ as *mut _,
                std::mem::size_of::<i32>(),
                ptr::null_mut(),
            );

            if result == 0 {
                return Err(anyhow!("Failed to read player team"));
            }

            Ok(team)
        }
    }

    fn read_memory<T>(&self, address: usize) -> Result<T> {
        self.memory_reader.read(address)
    }
}

#[repr(C)]
#[derive(Debug, Clone)]
struct CampState {
    team: i32,
    respawn_time: f32,
    last_kill_time: f32,
    is_alive: bool,
}

#[repr(C)]
#[derive(Debug, Clone)]
struct PlayerData {
    name: String,
    champion: String,
    team: i32,
    x: f32,
    y: f32,
    level: i32,
    kills: i32,
    deaths: i32,
    assists: i32,
}

impl Drop for LeagueClient {
    fn drop(&mut self) {
        if let Some(handle) = self.process_handle {
            unsafe {
                CloseHandle(handle);
            }
        }
    }
}
