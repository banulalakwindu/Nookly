// Many helpers (gfx shapes, palette) exist for future use.
#![allow(dead_code)]
//! Code shared by the notch (`nookly.exe`, src/main.rs) and the optional
//! taskbar add-on (`NooklyTaskbar.exe`, src/bin/nookly-taskbar.rs). Each exe
//! links only what it uses, so the notch download doesn't grow.
//!
//!   barcfg.rs the taskbar's settings (items, order, flags)
//!   comp.rs   shapes drawn by Windows' compositor
//!   feed.rs   widget values shared from the notch to the taskbar
//!   gfx.rs    Direct2D drawing, themes, the notch silhouette
//!   glass.rs  Liquid Glass backdrop capture and lens
//!   ui.rs     immediate-mode widgets and hit testing
//!   packaged.rs  the Microsoft Store's package: what's different in it
//!   pointer.rs  hearing that a still mouse moves again
//!   store.rs  %APPDATA%\Nookly\*.txt persistence and settings
//!   shell.rs  hide/restore the Windows taskbar, open its flyouts
//!   surfaces.rs  the taskbar widgets' pictures, drawn by the notch
//!   time.rs   local time helpers
//!   volume.rs  the programs that play sound, and their volumes
//!   watch.rs  hearing that a folder changed or a process ended
//!   when.rs   how long to sleep until something is due

pub mod barcfg;
pub mod comp;
pub mod feed;
pub mod gfx;
pub mod glass;
pub mod packaged;
pub mod pointer;
pub mod shell;
pub mod store;
pub mod surfaces;
pub mod time;
pub mod ui;
pub mod volume;
pub mod watch;
pub mod when;
