use anyhow::{Result, anyhow};
use log::{info, warn, error};
use std::time::Duration;
use tokio::time::interval;
use egui::{Color32, FontId, Stroke, Vec2, Pos2, Rect};
use winit::window::WindowBuilder;
use winit::event_loop::{EventLoop, EventLoopBuilder};
use winit::event::{Event, WindowEvent, KeyboardInput, VirtualKeyCode};
use wgpu;

use crate::league::GameState;
use crate::timers::JungleTimers;

pub struct OverlayRenderer {
    // WGPU and EGUI setup
    event_loop: EventLoop<()>,
    window: winit::window::Window,
    surface: wgpu::Surface,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    size: winit::dpi::PhysicalSize<u32>,
    egui_ctx: egui::Context,
    egui_winit: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
    
    // Overlay state
    visible: bool,
    transparent: bool,
    always_on_top: bool,
    
    // Configuration
    config: crate::config::Config,
}

impl OverlayRenderer {
    pub async fn new(config: crate::config::Config) -> Result<Self> {
        info!("Initializing overlay renderer...");

        // Create event loop
        let event_loop = EventLoopBuilder::with_user_event().build();
        
        // Create window (transparent, always on top)
        let window = WindowBuilder::new()
            .with_title("League Overlay")
            .with_transparent(true)
            .with_decorations(false)
            .with_always_on_top(true)
            .with_inner_size(winit::dpi::PhysicalSize::new(800, 600))
            .build(&event_loop)?;

        // Make window click-through (optional)
        #[cfg(target_os = "windows")]
        unsafe {
            use winapi::um::winuser::{SetWindowLongW, GWL_EXSTYLE, WS_EX_LAYERED, WS_EX_TRANSPARENT};
            let hwnd = window.hwnd() as winapi::shared::windef::HWND;
            SetWindowLongW(hwnd, GWL_EXSTYLE, WS_EX_LAYERED | WS_EX_TRANSPARENT);
        }

        // Initialize WGPU
        let instance = wgpu::Instance::new(wgpu::Backends::all());
        let surface = unsafe { instance.create_surface(&window) };
        let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }).await.ok_or_else(|| anyhow!("Failed to find suitable GPU adapter"))?;

        let (device, queue) = adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("Device"),
                features: wgpu::Features::empty(),
                limits: wgpu::Limits::default(),
            },
            None,
        ).await?;

        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface.get_preferred_format(&adapter).unwrap_or(wgpu::TextureFormat::Bgra8UnormSrgb),
            width: size.width,
            height: size.height,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: wgpu::CompositeAlphaMode::PreMultiplied,
        };

        surface.configure(&device, &config);

        // Initialize EGUI
        let egui_ctx = egui::Context::default();
        let egui_winit = egui_winit::State::new(&event_loop);
        let egui_renderer = egui_wgpu::Renderer::new(&device, &config, 1);

        info!("Overlay renderer initialized successfully");

        Ok(Self {
            event_loop,
            window,
            surface,
            device,
            queue,
            config,
            size,
            egui_ctx,
            egui_winit,
            egui_renderer,
            visible: true,
            transparent: true,
            always_on_top: true,
            config,
        })
    }

    pub async fn update(&mut self, game_state: &GameState, jungle_timers: &JungleTimers) -> Result<()> {
        // This would be called from the main loop
        // The actual rendering happens in the run() method
        Ok(())
    }

    pub async fn show_waiting_state(&mut self) -> Result<()> {
        // Show waiting for game state
        Ok(())
    }

    pub fn run(mut self, game_state_receiver: tokio::sync::mpsc::UnboundedReceiver<(GameState, JungleTimers)>) {
        info!("Starting overlay render loop");

        let mut current_game_state = GameState {
            is_in_game: false,
            game_time: 0.0,
            player_team: 0,
            objectives: vec![],
            players: vec![],
        };

        let mut current_jungle_timers = JungleTimers::new();

        self.event_loop.run(move |event, _, control_flow| {
            *control_flow = winit::event_loop::ControlFlow::Poll;

            // Handle incoming game state updates
            while let Ok((game_state, jungle_timers)) = game_state_receiver.try_recv() {
                current_game_state = game_state;
                current_jungle_timers = jungle_timers;
            }

            match event {
                Event::RedrawRequested(_) => {
                    if let Err(e) = self.render_frame(&current_game_state, &current_jungle_timers) {
                        error!("Render frame error: {}", e);
                    }
                }
                Event::WindowEvent { event, .. } => {
                    match event {
                        WindowEvent::CloseRequested => {
                            *control_flow = winit::event_loop::ControlFlow::Exit;
                        }
                        WindowEvent::Resized(new_size) => {
                            self.resize(new_size);
                        }
                        WindowEvent::KeyboardInput { input, .. } => {
                            if let KeyboardInput {
                                virtual_keycode: Some(virtual_code),
                                state: winit::event::ElementState::Pressed,
                                ..
                            } = input {
                                match virtual_code {
                                    VirtualKeyCode::F1 => self.visible = !self.visible,
                                    VirtualKeyCode::F2 => self.transparent = !self.transparent,
                                    VirtualKeyCode::Escape => {
                                        *control_flow = winit::event_loop::ControlFlow::Exit;
                                    }
                                    _ => {}
                                }
                            }
                        }
                        _ => {}
                    }
                }
                Event::MainEventsCleared => {
                    self.window.request_redraw();
                }
                _ => {}
            }

            // Update EGUI
            let raw_input = self.egui_winit.take_egui_input(&self.window);
            let egui_output = self.egui_ctx.run(raw_input, |ctx| {
                if self.visible {
                    self.render_ui(ctx, &current_game_state, &current_jungle_timers);
                }
            });

            self.egui_winit.handle_output(&self.window, egui_output);

            // Schedule next frame
            *control_flow = winit::event_loop::ControlFlow::WaitUntil(
                std::time::Instant::now() + Duration::from_millis(16) // ~60 FPS
            );
        });
    }

    fn render_frame(&mut self, game_state: &GameState, jungle_timers: &JungleTimers) -> Result<()> {
        let frame = self.surface.get_current_texture()?;
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Encoder"),
        });

        // Clear with transparent background
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Render Pass"),
            color_attachments: &[wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.0, // Transparent
                    }),
                    store: true,
                },
            }],
            depth_stencil_attachment: None,
        });

        // Render EGUI
        let clipped_meshes = self.egui_ctx.tessellate(self.egui_winit.tessellate);
        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point: self.window.scale_factor() as f32,
        };

        self.egui_renderer.update(&self.device, &self.queue, &clipped_meshes, &screen_descriptor);

        for (mesh, clip_rect) in clipped_meshes {
            let render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("EGUI Render Pass"),
                color_attachments: &[wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: true,
                    },
                }],
                depth_stencil_attachment: None,
            });

            self.egui_renderer.render(&render_pass, mesh, &screen_descriptor);
        }

        let command_buffer = encoder.finish();
        self.queue.submit(std::iter::once(command_buffer));
        frame.present();

        Ok(())
    }

    fn render_ui(&mut self, ctx: &mut egui::Context, game_state: &GameState, jungle_timers: &JungleTimers) {
        // Main overlay window
        egui::Window::new("League Overlay")
            .title_bar(false)
            .resizable(true)
            .default_size(Vec2::new(300.0, 400.0))
            .show(ctx, |ui| {
                if !game_state.is_in_game {
                    ui.centered_and_justified(|ui| {
                        ui.heading("Waiting for game...");
                        ui.label("Start League of Legends to see jungle timers");
                    });
                    return;
                }

                // Game time
                ui.horizontal(|ui| {
                    ui.label("Game Time:");
                    ui.label(format!("{:02}:{:02}", 
                        (game_state.game_time / 60.0) as i32,
                        (game_state.game_time % 60.0) as i32
                    ));
                });
                ui.separator();

                // Objective timers
                self.render_objective_timers(ui, jungle_timers);
                ui.separator();

                // Jungle camp timers
                self.render_jungle_timers(ui, jungle_timers);
            });

        // Mini timers window (always visible)
        egui::Window::new("Mini Timers")
            .title_bar(false)
            .resizable(false)
            .default_pos(Pos2::new(10.0, 10.0))
            .default_size(Vec2::new(150.0, 200.0))
            .show(ctx, |ui| {
                self.render_mini_timers(ui, jungle_timers);
            });
    }

    fn render_objective_timers(&self, ui: &mut egui::Ui, jungle_timers: &JungleTimers) {
        ui.heading("Objectives");
        
        let current_time = jungle_timers.get_all_timers(0.0); // This needs current game time
        
        for (name, status) in current_time.iter().take(3) { // Only show first 3 (Dragon, Baron, Herald)
            match status {
                crate::timers::TimerStatus::Ready => {
                    ui.colored_label(Color32::GREEN, format!("✓ {}", name));
                }
                crate::timers::TimerStatus::Urgent(time) => {
                    ui.colored_label(Color32::RED, format!("⚠ {} - {:.0}s", name, time));
                }
                crate::timers::TimerStatus::Soon(time) => {
                    ui.colored_label(Color32::YELLOW, format!("⏰ {} - {:.0}s", name, time));
                }
                crate::timers::TimerStatus::Waiting(time) => {
                    ui.label(format!("⏳ {} - {:.0}s", name, time));
                }
            }
        }
    }

    fn render_jungle_timers(&self, ui: &mut egui::Ui, jungle_timers: &JungleTimers) {
        ui.heading("Jungle Camps");
        
        // This would show detailed jungle timer information
        ui.label("Blue Buff: --:--");
        ui.label("Red Buff: --:--");
        ui.label("Wolves: --:--");
        ui.label("Gromp: --:--");
    }

    fn render_mini_timers(&self, ui: &mut egui::Ui, jungle_timers: &JungleTimers) {
        ui.heading("Quick View");
        
        // Show only the most important timers
        if let Some(dragon) = &jungle_timers.dragon {
            let status = dragon.get_status(0.0); // Needs current game time
            match status {
                crate::timers::TimerStatus::Ready => {
                    ui.colored_label(Color32::GREEN, "🐉 Ready");
                }
                crate::timers::TimerStatus::Urgent(time) => {
                    ui.colored_label(Color32::RED, format!("🐉 {:.0}s", time));
                }
                _ => {
                    ui.label("🐉 --:--");
                }
            }
        }
    }

    fn resize(&mut self, new_size: winit::dpi::PhysicalSize<u32>) {
        if new_size.width > 0 && new_size.height > 0 {
            self.size = new_size;
            self.config.width = new_size.width;
            self.config.height = new_size.height;
            self.surface.configure(&self.device, &self.config);
        }
    }
}
