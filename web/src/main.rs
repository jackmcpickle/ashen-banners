//! The browser's host for the close-up of Jade Ford. What happens there is Blood, in a WebAssembly module of its own;
//! this draws it and listens to the visitor. So there is nothing here but for a browser.
#[cfg(target_arch = "wasm32")]
mod browser;
#[cfg(target_arch = "wasm32")]
mod ford;
#[cfg(target_arch = "wasm32")]
mod gpu;

fn main() {
    #[cfg(target_arch = "wasm32")]
    browser::start();
}
