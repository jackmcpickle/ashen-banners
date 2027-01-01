#[cfg(target_arch = "wasm32")]
mod browser;
mod camera;
#[cfg(target_arch = "wasm32")]
mod gpu;
#[cfg(any(target_arch = "wasm32", test))]
mod hair;

fn main() {
    #[cfg(target_arch = "wasm32")]
    browser::start();
}
mod motion;
#[cfg(any(target_arch = "wasm32", test))]
mod spells;
#[cfg(test)]
mod validation;
