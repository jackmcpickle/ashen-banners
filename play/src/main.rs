//! The browser's host for the whole game. The game itself is Blood, compiled to a WebAssembly module of its own;
//! this draws, listens and plays sound for it, as `game/native` does on a Mac.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
mod abi;
#[cfg(target_arch = "wasm32")]
mod draw;
#[cfg(target_arch = "wasm32")]
mod online;
#[cfg(target_arch = "wasm32")]
mod page;
mod pace;
#[cfg(target_arch = "wasm32")]
mod phone;
mod shaders;

fn main() {
    #[cfg(target_arch = "wasm32")]
    page::start();
}
