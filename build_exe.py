import tkinter as tk
from tkinter import ttk, font
import requests
import json
import time
import threading
import psutil
from datetime import datetime, timedelta
import win32gui
import win32con
import win32api
import urllib3
import sys
import os

# Disable HTTPS warnings
urllib3.disable_warnings(urllib3.exceptions.InsecureRequestWarning)

# Add resources directory for PyInstaller
if getattr(sys, 'frozen', False):
    os.chdir(sys._MEIPASS)

class JungleTimer:
    def __init__(self, name, duration_seconds):
        self.name = name
        self.duration = duration_seconds
        self.last_kill_time = None
        self.respawn_time = None
        
    def update(self, current_time):
        if self.last_kill_time:
            self.respawn_time = self.last_kill_time + self.duration
    
    def time_until_respawn(self, current_time):
        if not self.last_kill_time:
            return -1  # Not killed yet
        
        respawn_time = self.last_kill_time + self.duration
        return respawn_time - current_time
    
    def get_status(self, current_time):
        remaining = self.time_until_respawn(current_time)
        
        if remaining <= 0 and self.last_kill_time:
            return "READY"
        elif remaining <= 0:
            return "UNKNOWN"
        elif remaining < 30:
            return "URGENT"
        elif remaining < 60:
            return "SOON"
        else:
            return "WAITING"

class LeagueOverlay:
    def __init__(self):
        self.root = tk.Tk()
        self.setup_window()
        
        # Game state
        self.game_time = 0.0
        self.is_in_game = False
        self.running = True
        
        # Jungle timers
        self.timers = {
            'dragon': JungleTimer('Dragon', 360),
            'baron': JungleTimer('Baron', 360),
            'herald': JungleTimer('Herald', 300),
            'blue_buff_ally': JungleTimer('Blue Buff', 300),
            'blue_buff_enemy': JungleTimer('Blue Buff', 300),
            'red_buff_ally': JungleTimer('Red Buff', 300),
            'red_buff_enemy': JungleTimer('Red Buff', 300),
        }
        
        # UI setup
        self.setup_ui()
        
        # Start background threads
        self.start_background_tasks()
        
        # Bind hotkeys
        self.setup_hotkeys()
        
    def setup_window(self):
        self.root.title("🎮 League Overlay")
        self.root.geometry("400x600+100+100")  # Position at 100,100
        self.root.configure(bg='#1e1e1e')
        
        # Make window always on top
        self.root.attributes('-topmost', True)
        self.root.attributes('-alpha', 0.85)
        
        # DON'T remove window decorations - this causes issues
        # self.root.overrideredirect(False)
        
        # Dark theme
        self.root.tk_setPalette(background='#1e1e1e', 
                               foreground='#ffffff',
                               activeBackground='#2d2d2d',
                               activeForeground='#ffffff')
        
    def setup_ui(self):
        # Main container
        main_frame = ttk.Frame(self.root, style='Dark.TFrame')
        main_frame.pack(fill=tk.BOTH, expand=True, padx=10, pady=10)
        
        # Configure dark theme
        style = ttk.Style()
        style.theme_use('clam')
        style.configure('Dark.TFrame', background='#1e1e1e')
        style.configure('Dark.TLabel', background='#1e1e1e', foreground='#ffffff')
        style.configure('Dark.TButton', background='#2d2d2d', foreground='#ffffff')
        
        # Title
        title_label = tk.Label(main_frame, text="🎮 League Overlay", 
                              font=('Arial', 16, 'bold'),
                              bg='#1e1e1e', fg='#00ff00')
        title_label.pack(pady=(0, 10))
        
        # Game status frame
        self.status_frame = ttk.Frame(main_frame, style='Dark.TFrame')
        self.status_frame.pack(fill=tk.X, pady=(0, 10))
        
        self.status_label = tk.Label(self.status_frame, text="🎮 Status: Waiting for game...",
                                   font=('Arial', 12),
                                   bg='#1e1e1e', fg='#ffff00')
        self.status_label.pack()
        
        self.time_label = tk.Label(self.status_frame, text="⏱️ Time: 00:00",
                                  font=('Arial', 12),
                                  bg='#1e1e1e', fg='#ffffff')
        self.time_label.pack()
        
        # Control buttons
        control_frame = ttk.Frame(main_frame, style='Dark.TFrame')
        control_frame.pack(fill=tk.X, pady=(0, 10))
        
        self.start_btn = tk.Button(control_frame, text="🚀 Start Demo",
                                  command=self.start_demo,
                                  bg='#2d2d2d', fg='#ffffff',
                                  font=('Arial', 10))
        self.start_btn.pack(side=tk.LEFT, padx=(0, 5))
        
        self.test_btn = tk.Button(control_frame, text="🔧 Test API",
                                  command=self.test_api_connection,
                                  bg='#2d2d2d', fg='#ffffff',
                                  font=('Arial', 10))
        self.test_btn.pack(side=tk.LEFT, padx=5)
        
        self.reset_btn = tk.Button(control_frame, text="🔄 Reset",
                                  command=self.reset_timers,
                                  bg='#2d2d2d', fg='#ffffff',
                                  font=('Arial', 10))
        self.reset_btn.pack(side=tk.LEFT, padx=5)
        
        self.pause_btn = tk.Button(control_frame, text="⏸️ Pause",
                                  command=self.toggle_pause,
                                  bg='#2d2d2d', fg='#ffffff',
                                  font=('Arial', 10))
        self.pause_btn.pack(side=tk.LEFT, padx=5)
        
        # Epic objectives section
        epic_frame = ttk.LabelFrame(main_frame, text="🐉 Epic Objectives", style='Dark.TFrame')
        epic_frame.pack(fill=tk.X, pady=(0, 10))
        
        self.epic_labels = {}
        for timer_name in ['dragon', 'baron', 'herald']:
            frame = ttk.Frame(epic_frame, style='Dark.TFrame')
            frame.pack(fill=tk.X, padx=5, pady=2)
            
            name_label = tk.Label(frame, text=timer_name.title(),
                                font=('Arial', 10),
                                bg='#1e1e1e', fg='#ffffff',
                                width=15, anchor='w')
            name_label.pack(side=tk.LEFT)
            
            status_label = tk.Label(frame, text="--:--",
                                   font=('Arial', 10, 'bold'),
                                   bg='#1e1e1e', fg='#888888',
                                   width=15, anchor='e')
            status_label.pack(side=tk.RIGHT)
            
            self.epic_labels[timer_name] = status_label
        
        # Jungle camps section
        jungle_frame = ttk.LabelFrame(main_frame, text="🌴 Jungle Camps", style='Dark.TFrame')
        jungle_frame.pack(fill=tk.X, pady=(0, 10))
        
        # Ally team
        ally_frame = ttk.Frame(jungle_frame, style='Dark.TFrame')
        ally_frame.pack(fill=tk.X, padx=5, pady=2)
        
        tk.Label(ally_frame, text="💙 Your Team:",
                font=('Arial', 10, 'bold'),
                bg='#1e1e1e', fg='#00aaff').pack(anchor='w')
        
        self.ally_labels = {}
        for timer_name in ['blue_buff_ally', 'red_buff_ally']:
            frame = ttk.Frame(ally_frame, style='Dark.TFrame')
            frame.pack(fill=tk.X, padx=15, pady=1)
            
            name_label = tk.Label(frame, text=timer_name.replace('_ally', '').title(),
                                font=('Arial', 9),
                                bg='#1e1e1e', fg='#ffffff',
                                width=12, anchor='w')
            name_label.pack(side=tk.LEFT)
            
            status_label = tk.Label(frame, text="--:--",
                                   font=('Arial', 9),
                                   bg='#1e1e1e', fg='#888888',
                                   width=12, anchor='e')
            status_label.pack(side=tk.RIGHT)
            
            self.ally_labels[timer_name] = status_label
        
        # Enemy team
        enemy_frame = ttk.Frame(jungle_frame, style='Dark.TFrame')
        enemy_frame.pack(fill=tk.X, padx=5, pady=2)
        
        tk.Label(enemy_frame, text="❤️ Enemy Team:",
                font=('Arial', 10, 'bold'),
                bg='#1e1e1e', fg='#ff4444').pack(anchor='w')
        
        self.enemy_labels = {}
        for timer_name in ['blue_buff_enemy', 'red_buff_enemy']:
            frame = ttk.Frame(enemy_frame, style='Dark.TFrame')
            frame.pack(fill=tk.X, padx=15, pady=1)
            
            name_label = tk.Label(frame, text=timer_name.replace('_enemy', '').title(),
                                font=('Arial', 9),
                                bg='#1e1e1e', fg='#ffffff',
                                width=12, anchor='w')
            name_label.pack(side=tk.LEFT)
            
            status_label = tk.Label(frame, text="--:--",
                                   font=('Arial', 9),
                                   bg='#1e1e1e', fg='#888888',
                                   width=12, anchor='e')
            status_label.pack(side=tk.RIGHT)
            
            self.enemy_labels[timer_name] = status_label
        
        # Instructions
        instructions = tk.Label(main_frame, text="Press F1 to toggle visibility\nESC to exit\nYou can drag this window to move it",
                              font=('Arial', 9),
                              bg='#1e1e1e', fg='#888888')
        instructions.pack(pady=(10, 0))
        
    def setup_hotkeys(self):
        # F1 to toggle visibility
        self.root.bind('<F1>', self.toggle_visibility)
        # ESC to exit
        self.root.bind('<Escape>', self.exit_app)
        
    def toggle_visibility(self, event=None):
        current_state = self.root.attributes('-alpha')
        if current_state > 0.1:
            self.root.attributes('-alpha', 0.1)  # Almost invisible
        else:
            self.root.attributes('-alpha', 0.9)  # Visible
            
    def exit_app(self, event=None):
        self.running = False
        self.root.quit()
        
    def test_api_connection(self):
        """Test if League API is accessible without being in game"""
        print("=== API Connection Test ===")
        
        # Test 1: Check if League process is running
        league_running = self.check_league_process()
        print(f"League process running: {league_running}")
        
        if not league_running:
            self.status_label.config(text="🔧 Test: League NOT running", fg='#ff0000')
            return
        
        # Test 2: Try to connect to API endpoints
        endpoints = [
            'https://127.0.0.1:2999/liveclientdata/gamestats',
            'https://127.0.0.1:2999/liveclientdata/playerlist', 
            'https://127.0.0.1:2999/liveclientdata/eventdata'
        ]
        
        connected_endpoints = []
        for endpoint in endpoints:
            try:
                response = requests.get(endpoint, timeout=2, verify=False)
                if response.status_code == 200:
                    data = response.json()
                    connected_endpoints.append(endpoint.split('/')[-1])
                    print(f"✅ {endpoint}: {len(data)} items")
                else:
                    print(f"❌ {endpoint}: Status {response.status_code}")
            except Exception as e:
                print(f"❌ {endpoint}: {e}")
        
        # Update status
        if connected_endpoints:
            status_text = f"🔧 API OK: {len(connected_endpoints)} endpoints"
            self.status_label.config(text=status_text, fg='#00ff00')
            print(f"✅ Connected to: {connected_endpoints}")
        else:
            self.status_label.config(text="🔧 API: Not accessible", fg='#ff0000')
            print("❌ No endpoints accessible - start a game and try again")
        
    def start_demo(self):
        self.is_in_game = True
        self.game_time = 0.0
        self.status_label.config(text="🎮 Status: Demo Mode", fg='#00ff00')
        
        # Set some demo timers to show how it works
        self.timers['dragon'].last_kill_time = 150  # Dragon killed at 2:30
        self.timers['blue_buff_ally'].last_kill_time = 60  # Blue buff at 1:00
        self.timers['red_buff_enemy'].last_kill_time = 90  # Enemy red at 1:30
        
    def toggle_pause(self):
        self.is_in_game = not self.is_in_game
        if self.is_in_game:
            self.status_label.config(text="🎮 Status: In Game", fg='#00ff00')
            self.pause_btn.config(text="⏸️ Pause")
        else:
            self.status_label.config(text="🎮 Status: Paused", fg='#ffff00')
            self.pause_btn.config(text="▶️ Resume")
            
    def reset_timers(self):
        for timer in self.timers.values():
            timer.last_kill_time = None
            timer.respawn_time = None
        self.game_time = 0.0
        
    def start_background_tasks(self):
        # Update game state thread
        def update_game_state():
            while self.running:
                try:
                    # Try to get real League data
                    league_data = self.get_live_client_data()
                    events_data = self.get_live_events()
                    
                    if league_data and self.is_in_game:
                        # Use real game time from League
                        if 'gameTime' in league_data:
                            self.game_time = league_data['gameTime']
                        
                        # Process events for objective kills
                        if events_data and 'Events' in events_data:
                            self.process_league_events(events_data['Events'])
                    
                    elif self.is_in_game:
                        # Fallback to demo mode if no League data
                        self.game_time += 0.1  # 100ms = 0.1 seconds
                        
                        # Simulate some objective kills for demonstration
                        if self.game_time > 120 and self.timers['dragon'].last_kill_time is None:
                            self.timers['dragon'].last_kill_time = 120
                            
                        if self.game_time > 180 and self.timers['blue_buff_ally'].last_kill_time is None:
                            self.timers['blue_buff_ally'].last_kill_time = 180
                            
                        if self.game_time > 240 and self.timers['baron'].last_kill_time is None:
                            self.timers['baron'].last_kill_time = 240
                            
                        if self.game_time > 300 and self.timers['red_buff_enemy'].last_kill_time is None:
                            self.timers['red_buff_enemy'].last_kill_time = 300
                    
                    # Update all timers
                    for timer in self.timers.values():
                        timer.update(self.game_time)
                
                except Exception as e:
                    print(f"Error in game state update: {e}")
                
                time.sleep(0.1)  # Update every 100ms
        
        # Update UI thread
        def update_ui():
            while self.running:
                try:
                    # Update status based on League connection
                    if self.check_league_process():
                        if self.is_in_game:
                            self.status_label.config(text="🎮 Status: Connected to League", fg='#00ff00')
                        else:
                            self.status_label.config(text="🎮 Status: League running - Enter game", fg='#ffff00')
                    else:
                        self.status_label.config(text="🎮 Status: Waiting for League...", fg='#888888')
                    
                    # Update time display
                    minutes = int(self.game_time // 60)
                    seconds = int(self.game_time % 60)
                    self.time_label.config(text=f"⏱️ Time: {minutes:02d}:{seconds:02d}")
                    
                    # Update epic objectives
                    for timer_name, label in self.epic_labels.items():
                        timer = self.timers[timer_name]
                        status = timer.get_status(self.game_time)
                        remaining = timer.time_until_respawn(self.game_time)
                        
                        if status == "READY":
                            label.config(text="✅ READY", fg='#00ff00')
                        elif status == "URGENT":
                            label.config(text=f"⚠️ {remaining:.0f}s", fg='#ff0000')
                        elif status == "SOON":
                            label.config(text=f"⏰ {remaining:.0f}s", fg='#ffff00')
                        elif status == "WAITING":
                            label.config(text=f"⏳ {remaining:.0f}s", fg='#888888')
                        else:
                            label.config(text="--:--", fg='#888888')
                    
                    # Update ally timers
                    for timer_name, label in self.ally_labels.items():
                        timer = self.timers[timer_name]
                        status = timer.get_status(self.game_time)
                        remaining = timer.time_until_respawn(self.game_time)
                        
                        if status == "READY":
                            label.config(text="✅", fg='#00ff00')
                        elif status == "URGENT":
                            label.config(text=f"{remaining:.0f}s", fg='#ff0000')
                        elif status == "SOON":
                            label.config(text=f"{remaining:.0f}s", fg='#ffff00')
                        elif status == "WAITING":
                            label.config(text=f"{remaining:.0f}s", fg='#888888')
                        else:
                            label.config(text="--", fg='#888888')
                    
                    # Update enemy timers
                    for timer_name, label in self.enemy_labels.items():
                        timer = self.timers[timer_name]
                        status = timer.get_status(self.game_time)
                        remaining = timer.time_until_respawn(self.game_time)
                        
                        if status == "READY":
                            label.config(text="✅", fg='#00ff00')
                        elif status == "URGENT":
                            label.config(text=f"{remaining:.0f}s", fg='#ff0000')
                        elif status == "SOON":
                            label.config(text=f"{remaining:.0f}s", fg='#ffff00')
                        elif status == "WAITING":
                            label.config(text=f"{remaining:.0f}s", fg='#888888')
                        else:
                            label.config(text="--", fg='#888888')
                
                except Exception as e:
                    print(f"Error in UI update: {e}")
                
                time.sleep(0.1)  # Update UI every 100ms
        
        # Start threads
        game_thread = threading.Thread(target=update_game_state, daemon=True)
        ui_thread = threading.Thread(target=update_ui, daemon=True)
        
        game_thread.start()
        ui_thread.start()
        
    def check_league_process(self):
        """Check if League of Legends is running"""
        for proc in psutil.process_iter(['pid', 'name']):
            try:
                if 'league' in proc.info['name'].lower():
                    return True
            except (psutil.NoSuchProcess, psutil.AccessDenied):
                continue
        return False
    
    def process_league_events(self, events):
        """Process League events to update objective timers"""
        try:
            for event in events:
                event_name = event.get('EventName', '')
                event_time = event.get('EventTime', 0)
                killer_team = event.get('KillerTeam', 0)
                
                # Show ALL events in practice mode to find the right names
                if 'Kill' in event_name or 'buff' in event_name.lower() or 'jungle' in event_name.lower():
                    print(f"🔍 Found: {event_name} at {event_time:.1f}s")
                
                # Team 100 = Blue Team (your team in most cases)
                # Team 200 = Red Team (enemy team in most cases)
                
                if event_name == 'DragonKill':
                    self.timers['dragon'].last_kill_time = event_time
                    print(f"🐉 Dragon killed! Respawn in 6min")
                    
                elif event_name == 'BaronKill':
                    self.timers['baron'].last_kill_time = event_time
                    print(f"👑 Baron killed! Respawn in 6min")
                    
                elif event_name == 'HeraldKill':
                    self.timers['herald'].last_kill_time = event_time
                    print(f"🐦 Herald killed! Respawn in 5min")
                    
                elif event_name == 'BlueGolemKill':
                    if killer_team == 100:
                        self.timers['blue_buff_ally'].last_kill_time = event_time
                        print(f"💙 Blue Buff (your team) killed! Respawn in 5min")
                    else:
                        self.timers['blue_buff_enemy'].last_kill_time = event_time
                        print(f"❤️ Blue Buff (enemy) killed! Respawn in 5min")
                        
                elif event_name == 'RedLizardKill':
                    if killer_team == 100:
                        self.timers['red_buff_ally'].last_kill_time = event_time
                        print(f"💙 Red Buff (your team) killed! Respawn in 5min")
                    else:
                        self.timers['red_buff_enemy'].last_kill_time = event_time
                        print(f"❤️ Red Buff (enemy) killed! Respawn in 5min")
                        
        except Exception as e:
            print(f"Error: {e}")
    
    def get_live_client_data(self):
        """Get data from League's Live Client API"""
        try:
            # Check if League is running
            if not self.check_league_process():
                return None
                
            # Try to get game stats
            response = requests.get('https://127.0.0.1:2999/liveclientdata/gamestats', 
                                    timeout=1, verify=False)
            if response.status_code == 200:
                game_data = response.json()
                
                # Update game time
                if 'gameTime' in game_data:
                    self.game_time = game_data['gameTime']
                    self.is_in_game = True
                
                return game_data
                
            # Try to get player list
            response = requests.get('https://127.0.0.1:2999/liveclientdata/playerlist', 
                                    timeout=1, verify=False)
            if response.status_code == 200:
                players = response.json()
                if players:  # If we have players, we're in game
                    self.is_in_game = True
                    return {'players': players}
                    
        except requests.exceptions.RequestException:
            # League not running or not in game
            self.is_in_game = False
        except Exception as e:
            print(f"Error getting League data: {e}")
            
        return None
    
    def get_live_events(self):
        """Get events from League's Live Client API"""
        try:
            response = requests.get('https://127.0.0.1:2999/liveclientdata/eventdata', 
                                    timeout=1, verify=False)
            if response.status_code == 200:
                events = response.json()
                return events
        except Exception:
            pass
        return None
    
    def run(self):
        """Start the application"""
        self.root.mainloop()

def main():
    app = LeagueOverlay()
    app.run()

if __name__ == "__main__":
    main()
